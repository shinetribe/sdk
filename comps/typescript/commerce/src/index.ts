export interface Scope {
  store: number
  payer: number
}

export interface MarketSession {
  actor: number
  installation: number
  attachmentRevision: number
}

export interface MarketListing {
  item: number
  revision: number
  seller: number
  unitPriceMinor: number
  returnWindowSeconds: number
}

export interface MarketCheckoutLine {
  item: number
  revision: number
  quantity: number
}

export interface MarketCheckout extends Scope {
  payerBindingRevision?: number
  attachmentRevision: number
  reference: string
  lines: readonly MarketCheckoutLine[]
  amountMinor: number
}

export interface MarketReceiptLine extends MarketCheckoutLine {
  seller: number
  amountMinor: number
  returnWindowSeconds: number
}

export interface MarketReceipt {
  lines: MarketReceiptLine[]
  amountMinor: number
}

export interface IdentifiedMarketReceipt extends MarketReceipt, Scope {
  reference: string
}

export interface MarketOrder {
  reference: string
  paidAt: number
  amountMinor: number
}

export interface SellerOfferProposal extends Scope {
  /** Supply the seller account as the wire `payer`. */
  payer: number
  item: number
  revision: number
  unitPriceMinor: number
  returnWindowSeconds: number
  confirmationLimitSeconds?: number
}

export type OfferProposalState = 'pending' | 'approved' | 'declined' | 'superseded'
type OfferProposalIdentity = Pick<SellerOfferProposal, 'store' | 'payer' | 'item' | 'revision'>

export interface SellerItem {
  item: number
  nextRevision: number | null
  pending: boolean
}

interface MerchantContracts {
  '/v1/confirm/complete': [{ code: string; state: string }, { session: string }]
  '/v1/billing/session': [{ store: number }, MarketSession & { payer: number; payerBindingRevision?: number }]
  '/v1/market/session': [{ store: number }, MarketSession]
  '/v1/market/listings': [Scope & { afterItem: number; attachmentRevision?: number }, { listings: MarketListing[]; nextAfterItem: number | null }]
  '/v1/market/checkout': [MarketCheckout, MarketReceipt]
  '/v1/market/receipt': [Scope & { attachmentRevision: number; reference: string }, MarketReceipt]
  '/v1/market/checkout-with-identity': [MarketCheckout, IdentifiedMarketReceipt]
  '/v1/market/receipt-with-identity': [Scope & { attachmentRevision: number; reference: string }, IdentifiedMarketReceipt]
  '/v1/market/checkout/retire': [Scope & { attachmentRevision: number; reference: string }, { retired: true }]
  '/v1/market/checkout/retire-with-identity': [
    Scope & { attachmentRevision: number; reference: string }, Scope & { reference: string; retired: true },
  ]
  '/v1/market/orders': [Scope & { before: number; attachmentRevision?: number }, { orders: MarketOrder[]; nextBefore: number | null }]
  '/v1/catalog/offer-proposals': [SellerOfferProposal, { accepted: true }]
  '/v1/catalog/offer-proposals/with-receipt': [SellerOfferProposal, SellerOfferProposal & { accepted: true }]
  '/v1/catalog/offer-proposals/status': [OfferProposalIdentity, { state: OfferProposalState }]
  '/v1/catalog/offer-proposals/status-with-identity': [
    OfferProposalIdentity, OfferProposalIdentity & { state: OfferProposalState },
  ]
  '/v1/catalog/seller-items': [Scope & { afterItem: number }, { items: SellerItem[]; nextAfterItem: number | null }]
  '/v1/catalog/seller-accounts': [{ store: number; afterSeller: number }, { accounts: number[]; nextAfterSeller: number | null }]
}

const merchantRoutes = {
  '/v1/confirm/complete': true,
  '/v1/billing/session': true,
  '/v1/market/session': true,
  '/v1/market/listings': true,
  '/v1/market/checkout': true,
  '/v1/market/receipt': true,
  '/v1/market/checkout-with-identity': true,
  '/v1/market/receipt-with-identity': true,
  '/v1/market/checkout/retire': true,
  '/v1/market/checkout/retire-with-identity': true,
  '/v1/market/orders': true,
  '/v1/catalog/offer-proposals': true,
  '/v1/catalog/offer-proposals/with-receipt': true,
  '/v1/catalog/offer-proposals/status': true,
  '/v1/catalog/offer-proposals/status-with-identity': true,
  '/v1/catalog/seller-items': true,
  '/v1/catalog/seller-accounts': true,
} satisfies Record<keyof MerchantContracts, true>

interface ConfirmBrowser {
  cookie: string
  origin: string
}

interface MerchantProblem {
  error: string
  code?: number
}

async function readReply(stream: ReadableStream<Uint8Array> | null): Promise<unknown> {
  if (!stream) throw new Error('Commerce response body is missing')
  const reader = stream.getReader()
  const bytes = new Uint8Array(4096)
  let size = 0
  try {
    while (true) {
      const { done, value } = await reader.read()
      if (done) break
      if (value.length > bytes.length - size) {
        await reader.cancel()
        throw new Error('Commerce response body is too large')
      }
      bytes.set(value, size)
      size += value.length
    }
  } finally {
    reader.releaseLock()
  }
  return JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(bytes.subarray(0, size)))
}

function commerceOrigin(origin: string) {
  const upstream = new URL(origin)
  if (upstream.protocol !== 'https:' || !upstream.hostname || upstream.href !== `${upstream.origin}/`) {
    throw new Error('Expected an HTTPS Commerce origin')
  }
  return upstream
}

export const marketContractRevision = 3

export function createMarketContractReader(origin: string, { fetchRequest = fetch } = {}) {
  return marketContractReader(origin, fetchRequest, false)
}

export function createMarketStorefrontContractReader(origin: string, { fetchRequest = fetch } = {}) {
  return marketContractReader(origin, fetchRequest, true)
}

function marketContractReader(origin: string, fetchRequest: typeof fetch, requireIdentifiedOfferProposals: boolean) {
  const endpoint = new URL('/v1/market/contract', commerceOrigin(origin))
  return async () => {
    const response = await fetchRequest(endpoint, { redirect: 'error', signal: AbortSignal.timeout(5000) })
    if (response.status !== 200) return false
    const body = await readReply(response.body)
    return typeof body === 'object' && body !== null &&
      'revision' in body && body.revision === marketContractRevision &&
      'attachmentScopedReads' in body && body.attachmentScopedReads === true &&
      'payerBindingFence' in body && body.payerBindingFence === true &&
      'identifiedReceipts' in body && body.identifiedReceipts === true &&
      'identifiedCheckoutRetirement' in body && body.identifiedCheckoutRetirement === true &&
      (!requireIdentifiedOfferProposals || ('identifiedOfferProposals' in body && body.identifiedOfferProposals === true))
  }
}

export function createCommerceClient(origin: string, { fetchRequest = fetch } = {}) {
  const upstream = commerceOrigin(origin)
  return async <Path extends keyof MerchantContracts>(
    path: Path,
    session: string | null,
    body: MerchantContracts[Path][0],
    confirmBrowser?: ConfirmBrowser,
  ): Promise<{ status: number; body: MerchantContracts[Path][1] | MerchantProblem }> => {
    if (!Object.hasOwn(merchantRoutes, path) || (confirmBrowser && path !== '/v1/confirm/complete')) {
      throw new Error('Invalid Commerce operation')
    }
    const headers: Record<string, string> = { 'content-type': 'application/json' }
    if (session) headers.authorization = `Bearer ${session}`
    if (confirmBrowser) {
      headers.cookie = `__Host-commerce-confirm=${confirmBrowser.cookie}`
      headers.origin = confirmBrowser.origin
    }
    const response = await fetchRequest(new URL(path, upstream), {
      method: 'POST',
      redirect: 'error',
      headers,
      body: JSON.stringify(body),
      signal: AbortSignal.timeout(5000),
    })
    try {
      const reply = await readReply(response.body) as MerchantContracts[Path][1] | MerchantProblem
      return { status: response.status, body: reply }
    } catch (error) {
      if (response.ok) throw error
      return { status: response.status, body: { error: 'commerce_error_body_unavailable' } }
    }
  }
}
