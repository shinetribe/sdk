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
    const response = await this.fetchImpl(this.endpoint, {
      method: "POST",
      headers: {
        Authorization: `Bearer ${this.options.bearerToken}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify(message),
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
    if (envelope.type_ !== expectedType) {
      throw new ProtocolError(
        `expected response type ${expectedType}, received ${envelope.type_}`,
      );
    }
    return decodeBody<TResponse>(envelope);
  }
}
