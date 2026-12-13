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
	"strings"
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
	payload, err := json.Marshal(message)
	if err != nil {
		return fmt.Errorf("encode RBAC message: %w", err)
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, c.endpoint, bytes.NewReader(payload))
	if err != nil {
		return fmt.Errorf("build RBAC request: %w", err)
	}
	req.Header.Set("Authorization", "Bearer "+c.token)
	req.Header.Set("Content-Type", "application/json")
	resp, err := c.http.Do(req)
	if err != nil {
		return fmt.Errorf("send RBAC request: %w", err)
	}
	defer resp.Body.Close()
	responseBody, err := io.ReadAll(resp.Body)
	if err != nil {
		return fmt.Errorf("read RBAC response: %w", err)
	}
	if resp.StatusCode < 200 || resp.StatusCode >= 300 {
		return &ServiceError{StatusCode: resp.StatusCode, Body: string(responseBody)}
	}
	var envelope Message
	if err := json.Unmarshal(responseBody, &envelope); err != nil {
		return fmt.Errorf("decode RBAC response envelope: %w", err)
	}
	if envelope.Type != message.Type+".ok" {
		return fmt.Errorf("unexpected RBAC response type %q", envelope.Type)
	}
	return envelope.DecodeBody(dst)
}

// ServiceError describes a non-success HTTP response from RBAC.
type ServiceError struct {
	StatusCode int
	Body       string
}

func (e *ServiceError) Error() string {
	return fmt.Sprintf("RBAC returned HTTP %d: %s", e.StatusCode, e.Body)
}
