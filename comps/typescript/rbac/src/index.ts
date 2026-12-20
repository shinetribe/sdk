/** ShineTribe RBAC message transport client for backend applications. */

declare const Buffer: {
  from(value: string, encoding: string): { toString(encoding: string): string };
};

export interface Message<T = unknown> {
  id: string;
  from_id: string;
  to_ids: string[];
  type_: string;
  version: number;
  body: string;
}

export interface ClientOptions {
  /** Base URL of the RBAC service, or the full message endpoint. */
  endpoint: string;
  bearerToken: string;
  fetch?: FetchLike;
}

export interface FetchResponse {
  ok: boolean;
  status: number;
  text(): Promise<string>;
}

export type FetchLike = (
  input: string,
  init: {
    method: "POST";
    headers: Record<string, string>;
    body: string;
    redirect?: "manual";
    signal?: AbortSignal;
  },
) => Promise<FetchResponse>;

declare const fetch: FetchLike;

export class ServiceError extends Error {
  constructor(
    readonly status: number,
    readonly responseBody: string,
  ) {
    super(`RBAC returned HTTP ${status}: ${responseBody}`);
    this.name = "ServiceError";
  }
}

export class ProtocolError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "ProtocolError";
  }
}

function encodeBase64Utf8(value: string): string {
  return Buffer.from(value, "utf8").toString("base64");
}

function decodeBase64Utf8(value: string): string {
  return Buffer.from(value, "base64").toString("utf8");
}

/** Decode the JSON body embedded in a message envelope. */
export function decodeBody<T>(message: Message): T {
  try {
    return JSON.parse(decodeBase64Utf8(message.body)) as T;
  } catch (error) {
    throw new ProtocolError(`invalid RBAC message body: ${String(error)}`);
  }
}

/** Create the service's version 1 request envelope. */
export function createMessage<T>(
  id: string,
  fromId: string,
  type: string,
  body: T,
): Message<T> {
  return {
    id,
    from_id: fromId,
    to_ids: ["rbac-api"],
    type_: type,
    version: 1,
    body: encodeBase64Utf8(JSON.stringify(body)),
  };
}

/** Authenticated client for POST /api/v1/msg. */
export class Client {
  private readonly endpoint: string;
  private readonly fetchImpl: FetchLike;

  constructor(private readonly options: ClientOptions) {
    const endpoint = options.endpoint.replace(/\/+$/, "");
    this.endpoint = endpoint.endsWith("/api/v1/msg")
      ? endpoint
      : `${endpoint}/api/v1/msg`;
    this.fetchImpl = options.fetch ?? fetch;
  }

  /** Send one request and decode its corresponding .ok response body. */
  async send<TRequest, TResponse>(
    message: Message<TRequest>,
  ): Promise<TResponse> {
    return decodeBody<TResponse>(
      await exchange(this.fetchImpl, this.endpoint, this.options.bearerToken, message),
    );
  }
}

async function exchange(
  requestFetch: FetchLike,
  endpoint: string,
  bearerToken: string,
  message: Message,
  authorization = false,
): Promise<Message> {
  const headers: Record<string, string> = {
    Authorization: `Bearer ${bearerToken}`,
    "Content-Type": "application/json",
  };
  if (authorization) headers["Cache-Control"] = "no-store";
  const response = await requestFetch(endpoint, {
    method: "POST",
    headers,
    body: JSON.stringify(message),
    ...(authorization && {
      redirect: "manual" as const,
      signal: AbortSignal.timeout(10_000),
    }),
  });
  const responseBody = await response.text();
  if (!response.ok) {
    throw new ServiceError(response.status, responseBody);
  }

  let envelope: Message;
  try {
    envelope = JSON.parse(responseBody) as Message;
  } catch (error) {
    throw new ProtocolError(`invalid RBAC response envelope: ${String(error)}`);
  }
  const expectedType = `${message.type_}.ok`;
  if (envelope?.type_ !== expectedType) {
    throw new ProtocolError(
      `expected response type ${expectedType}, received ${envelope?.type_}`,
    );
  }
  return envelope;
}

export interface AuthorizationRequest {
  domainId: string;
  subjectId: string;
  action: string;
  resourceId: string;
}

export interface AuthorizationDecision {
  decision: "allow" | "deny";
  policyVersion: string;
}

export interface AuthorizationClientOptions {
  origin: string;
  senderId: string;
  bearerToken: string;
  fetch?: FetchLike;
}

/** Evaluates one authorization operation over a direct HTTPS POST. */
export class AuthorizationClient {
  private readonly endpoint: string;

  constructor(private readonly options: AuthorizationClientOptions) {
    let origin: URL;
    try {
      origin = new URL(options.origin);
    } catch {
      throw new ProtocolError("invalid RBAC authorization configuration");
    }
    if (origin.protocol !== "https:" || !origin.hostname || origin.pathname !== "/" ||
        origin.username || origin.password || /[?#]/.test(origin.href) ||
        !options.senderId.trim() || !options.bearerToken.trim()) {
      throw new ProtocolError("invalid RBAC authorization configuration");
    }
    this.endpoint = `${origin.origin}/api/v1/msg`;
  }

  async authorize(requestId: string, request: AuthorizationRequest): Promise<AuthorizationDecision> {
    const { domainId, subjectId, action, resourceId } = request;
    if ([requestId, domainId, subjectId, action, resourceId].some(
      (value) => typeof value !== "string" || !value.trim(),
    )) {
      throw new ProtocolError("invalid RBAC authorization request");
    }
    const message = createMessage(requestId, this.options.senderId, "rbac.authorize",
      { domainId, subjectId, action, resourceId });
    const response = await exchange(
      this.options.fetch ?? fetch, this.endpoint, this.options.bearerToken, message, true,
    );
    if (response.version !== 1 || typeof response.id !== "string" || !response.id.trim() ||
        response.from_id !== "rbac-api" || !Array.isArray(response.to_ids) ||
        response.to_ids.length !== 1 || response.to_ids[0] !== this.options.senderId) {
      throw new ProtocolError("RBAC authorization reply envelope does not match the request");
    }
    const reply = decodeBody<AuthorizationDecision & Partial<AuthorizationRequest>>(response);
    if ((reply?.decision !== "allow" && reply?.decision !== "deny") ||
        typeof reply.policyVersion !== "string" || !reply.policyVersion.trim() ||
        reply.subjectId !== subjectId || reply.action !== action || reply.resourceId !== resourceId ||
        (reply.domainId != null && reply.domainId !== domainId)) {
      throw new ProtocolError("RBAC authorization reply body does not match the request");
    }
    return { decision: reply.decision, policyVersion: reply.policyVersion };
  }
}
