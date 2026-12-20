package rbac

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"testing"
)

func TestAuthorizationV1Conformance(t *testing.T) {
	var fixture struct {
		SenderID         string
		RequestID        string
		Request          AuthorizationRequest
		Envelope         map[string]any
		Response         map[string]any
		InvalidEnvelopes []map[string]any
		InvalidResponses []map[string]any
	}
	data, err := os.ReadFile("../../../test/conformance/rbac-authorization.json")
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(data, &fixture); err != nil {
		t.Fatal(err)
	}
	t.Run("direct TLS request", func(t *testing.T) {
		server := httptest.NewTLSServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			var message Message
			var input AuthorizationRequest
			if r.URL.Path != messagePath || r.Method != http.MethodPost ||
				r.Header.Get("Authorization") != "Bearer fixture" ||
				r.Header.Get("Cache-Control") != "no-store" ||
				json.NewDecoder(r.Body).Decode(&message) != nil ||
				message.Type != "rbac.authorize" || message.ID != fixture.RequestID ||
				message.FromID != fixture.SenderID || message.DecodeBody(&input) != nil ||
				input != fixture.Request {
				t.Error("unexpected RBAC request")
				w.WriteHeader(http.StatusBadRequest)
				return
			}
			response := authorizationEnvelope(t, fixture.Envelope, fixture.Response)
			if err := json.NewEncoder(w).Encode(response); err != nil {
				t.Error(err)
			}
		}))
		defer server.Close()
		client, err := NewAuthorizationClient(server.URL, fixture.SenderID, "fixture")
		if err != nil {
			t.Fatal(err)
		}
		client.client.http.Transport = server.Client().Transport
		decision, err := client.Authorize(context.Background(), fixture.RequestID, fixture.Request)
		if err != nil || decision.Decision != Allow || decision.PolicyVersion != "policy-2" {
			t.Fatalf("authorization returned %+v, %v", decision, err)
		}
	})
	check := func(envelope, body map[string]any) (AuthorizationDecision, error) {
		return validateAuthorizationResponse(authorizationEnvelope(t, envelope, body), fixture.SenderID, fixture.Request)
	}
	if result, err := check(fixture.Envelope, overlay(fixture.Response, map[string]any{"decision": "deny"})); err != nil || result.Decision != Deny {
		t.Fatalf("denial returned %+v, %v", result, err)
	}
	for _, patch := range fixture.InvalidEnvelopes {
		if _, err := check(overlay(fixture.Envelope, patch), fixture.Response); err == nil {
			t.Errorf("accepted wrong envelope %+v", patch)
		}
	}
	for _, patch := range fixture.InvalidResponses {
		if _, err := check(fixture.Envelope, overlay(fixture.Response, patch)); err == nil {
			t.Errorf("accepted wrong response %+v", patch)
		}
	}
}

func overlay(original, patch map[string]any) map[string]any {
	merged := make(map[string]any, len(original)+len(patch))
	for field, value := range original {
		merged[field] = value
	}
	for field, value := range patch {
		merged[field] = value
	}
	return merged
}

func authorizationEnvelope(t *testing.T, envelope, body map[string]any) Message {
	t.Helper()
	bodyJSON, err := json.Marshal(body)
	if err != nil {
		t.Fatal(err)
	}
	encoded, err := json.Marshal(overlay(envelope, map[string]any{"body": base64.StdEncoding.EncodeToString(bodyJSON)}))
	if err != nil {
		t.Fatal(err)
	}
	var message Message
	if err := json.Unmarshal(encoded, &message); err != nil {
		t.Fatal(err)
	}
	return message
}
