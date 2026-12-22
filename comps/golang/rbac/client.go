// Package rbac provides a client for the RBAC message API.
package rbac

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strings"
	"time"
)

const messagePath = "/api/v1/msg"

// Message is the RBAC service message envelope. Body contains base64 JSON.
type Message struct {
	ID      string   `json:"id"`
	FromID  string   `json:"from_id"`
	ToIDs   []string `json:"to_ids"`
	Type    string   `json:"type_"`
	Version int      `json:"version"`
	Body    string   `json:"body"`
}

// DecodeBody decodes the base64 JSON message body into dst.
func (m Message) DecodeBody(dst any) error {
	body, err := base64.StdEncoding.DecodeString(m.Body)
	if err != nil {
		return fmt.Errorf("decode RBAC message body: %w", err)
	}
	if err := json.Unmarshal(body, dst); err != nil {
		return fmt.Errorf("decode RBAC JSON body: %w", err)
	}
	return nil
}

// Client calls RBAC using an application bearer token.
type Client struct {
	endpoint string
	token    string
	http     *http.Client
}

// NewClient uses baseURL/api/v1/msg.
func NewClient(baseURL, bearerToken string) *Client {
	return NewClientWithEndpoint(strings.TrimRight(baseURL, "/")+messagePath, bearerToken, nil)
}

// NewClientWithEndpoint creates a client with an explicit endpoint and optional HTTP client.
func NewClientWithEndpoint(endpoint, bearerToken string, httpClient *http.Client) *Client {
	if httpClient == nil {
		httpClient = http.DefaultClient
	}
	return &Client{endpoint: endpoint, token: bearerToken, http: httpClient}
}

// NewMessage encodes body and builds a version 1 RBAC message envelope.
func NewMessage(id, fromID, messageType string, body any) (Message, error) {
	encoded, err := json.Marshal(body)
	if err != nil {
		return Message{}, fmt.Errorf("encode RBAC request body: %w", err)
	}
	return Message{
		ID: id, FromID: fromID, ToIDs: []string{"rbac-api"}, Type: messageType,
		Version: 1, Body: base64.StdEncoding.EncodeToString(encoded),
	}, nil
}

// Send posts a message and decodes its .ok response envelope body into dst.
func (c *Client) Send(ctx context.Context, message Message, dst any) error {
	envelope, err := c.exchange(ctx, message, false)
	if err != nil {
		return err
	}
	return envelope.DecodeBody(dst)
}

func (c *Client) exchange(ctx context.Context, message Message, authorization bool) (Message, error) {
	payload, err := json.Marshal(message)
	if err != nil {
		return Message{}, fmt.Errorf("encode RBAC message: %w", err)
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, c.endpoint, bytes.NewReader(payload))
	if err != nil {
		return Message{}, fmt.Errorf("build RBAC request: %w", err)
	}
	req.Header.Set("Authorization", "Bearer "+c.token)
	req.Header.Set("Content-Type", "application/json")
	if authorization {
		req.Header.Set("Cache-Control", "no-store")
	}
	resp, err := c.http.Do(req)
	if err != nil {
		return Message{}, fmt.Errorf("send RBAC request: %w", err)
	}
	defer resp.Body.Close()
	responseBody, err := io.ReadAll(resp.Body)
	if err != nil {
		return Message{}, fmt.Errorf("read RBAC response: %w", err)
	}
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		return Message{}, &ServiceError{StatusCode: resp.StatusCode, Body: string(responseBody)}
	}
	var envelope Message
	if err := json.Unmarshal(responseBody, &envelope); err != nil {
		return Message{}, fmt.Errorf("decode RBAC response envelope: %w", err)
	}
	if envelope.Type != message.Type+".ok" {
		return Message{}, fmt.Errorf("unexpected RBAC response type %q", envelope.Type)
	}
	return envelope, nil
}

// AuthorizationRequest identifies one operation using server-derived inputs.
type AuthorizationRequest struct {
	DomainID   string `json:"domainId"`
	SubjectID  string `json:"subjectId"`
	Action     string `json:"action"`
	ResourceID string `json:"resourceId"`
}

type Decision string

const (
	Allow Decision = "allow"
	Deny  Decision = "deny"
)

type AuthorizationDecision struct {
	Decision      Decision `json:"decision"`
	PolicyVersion string   `json:"policyVersion"`
}

type AuthorizationClient struct {
	client   *Client
	senderID string
}

// NewAuthorizationClient accepts an HTTPS origin and an RBAC app JWT.
func NewAuthorizationClient(origin, senderID, bearerToken string) (*AuthorizationClient, error) {
	endpoint, err := url.Parse(origin)
	if err != nil || endpoint.Scheme != "https" || endpoint.Hostname() == "" ||
		(endpoint.Path != "" && endpoint.Path != "/") || endpoint.User != nil ||
		endpoint.ForceQuery || endpoint.RawQuery != "" || strings.Contains(origin, "#") ||
		strings.TrimSpace(senderID) == "" || strings.TrimSpace(bearerToken) == "" {
		return nil, fmt.Errorf("invalid RBAC authorization configuration")
	}
	endpoint.Path = messagePath
	httpClient := &http.Client{
		Timeout: 10 * time.Second,
		CheckRedirect: func(_ *http.Request, _ []*http.Request) error {
			return http.ErrUseLastResponse
		},
	}
	return &AuthorizationClient{
		client:   NewClientWithEndpoint(endpoint.String(), bearerToken, httpClient),
		senderID: senderID,
	}, nil
}

// Authorize returns an allow or deny for exactly the submitted operation.
func (c *AuthorizationClient) Authorize(ctx context.Context, requestID string, request AuthorizationRequest) (AuthorizationDecision, error) {
	for _, value := range []string{requestID, request.DomainID, request.SubjectID, request.Action, request.ResourceID} {
		if strings.TrimSpace(value) == "" {
			return AuthorizationDecision{}, fmt.Errorf("invalid RBAC authorization request")
		}
	}
	message, err := NewMessage(requestID, c.senderID, "rbac.authorize", request)
	if err != nil {
		return AuthorizationDecision{}, err
	}
	response, err := c.client.exchange(ctx, message, true)
	if err != nil {
		return AuthorizationDecision{}, err
	}
	return validateAuthorizationResponse(response, c.senderID, request)
}

func validateAuthorizationResponse(response Message, senderID string, request AuthorizationRequest) (AuthorizationDecision, error) {
	if response.Type != "rbac.authorize.ok" || response.Version != 1 || strings.TrimSpace(response.ID) == "" ||
		response.FromID != "rbac-api" || len(response.ToIDs) != 1 || response.ToIDs[0] != senderID {
		return AuthorizationDecision{}, fmt.Errorf("RBAC authorization reply envelope does not match the request")
	}
	var reply struct {
		AuthorizationDecision
		SubjectID  string  `json:"subjectId"`
		Action     string  `json:"action"`
		ResourceID string  `json:"resourceId"`
		DomainID   *string `json:"domainId"`
	}
	if err := response.DecodeBody(&reply); err != nil {
		return AuthorizationDecision{}, err
	}
	if (reply.Decision != Allow && reply.Decision != Deny) || strings.TrimSpace(reply.PolicyVersion) == "" ||
		reply.SubjectID != request.SubjectID || reply.Action != request.Action || reply.ResourceID != request.ResourceID ||
		(reply.DomainID != nil && *reply.DomainID != request.DomainID) {
		return AuthorizationDecision{}, fmt.Errorf("RBAC authorization reply body does not match the request")
	}
	return reply.AuthorizationDecision, nil
}

// ServiceError describes a non-success HTTP response from RBAC.
type ServiceError struct {
	StatusCode int
	Body       string
}

func (e *ServiceError) Error() string {
	return fmt.Sprintf("RBAC returned HTTP %d: %s", e.StatusCode, e.Body)
}
