import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import test from 'node:test'
import { createCommerceClient, createMarketContractReader, createMarketStorefrontContractReader } from '../dist/index.js'

const fixtures = JSON.parse(await readFile(
  new URL('../../../../test/conformance/commerce-merchant.json', import.meta.url),
  'utf8',
))

test('Market operations use the shared Commerce Merchant wire contract', async () => {
  for (const [path, fixture] of [
    ['/v1/billing/session', fixtures.billingSession],
    ['/v1/market/session', fixtures.market.session],
    ['/v1/market/listings', fixtures.market.listings],
    ['/v1/market/checkout', fixtures.market.checkout],
    ['/v1/market/receipt', fixtures.market.missingReceipt],
    ['/v1/market/checkout-with-identity', {
      ...fixtures.market.checkout,
      response: {
        ...fixtures.market.checkout.response,
        store: fixtures.market.checkout.request.store,
        payer: fixtures.market.checkout.request.payer,
        reference: fixtures.market.checkout.request.reference,
      },
    }],
    ['/v1/market/receipt-with-identity', fixtures.market.missingReceipt],
    ['/v1/market/checkout/retire-with-identity', {
      ...fixtures.market.missingReceipt,
      status: 200,
      response: {
        store: fixtures.market.missingReceipt.request.store,
        payer: fixtures.market.missingReceipt.request.payer,
        reference: fixtures.market.missingReceipt.request.reference,
        retired: true,
      },
    }],
    ['/v1/market/orders', fixtures.market.orders],
    ['/v1/catalog/offer-proposals', fixtures.sellerOfferProposal],
    ['/v1/catalog/offer-proposals/status', fixtures.sellerOfferProposalStatus],
    ['/v1/catalog/offer-proposals/with-receipt', {
      ...fixtures.sellerOfferProposal,
      response: { ...fixtures.sellerOfferProposal.request, accepted: true },
    }],
    ['/v1/catalog/offer-proposals/status-with-identity', {
      ...fixtures.sellerOfferProposalStatus,
      response: { ...fixtures.sellerOfferProposalStatus.request, state: 'declined' },
    }],
    ['/v1/catalog/seller-items', fixtures.sellerItems],
    ['/v1/catalog/seller-accounts', fixtures.sellerAccounts],
  ]) {
    const client = createCommerceClient('https://merchant.example', {
      fetchRequest: async (url, request) => {
        assert.equal(url.href, `https://merchant.example${path}`)
        assert.equal(request.method, 'POST')
        assert.equal(request.redirect, 'error')
        assert.equal(request.headers.authorization, 'Bearer fixture-session')
        assert.deepEqual(JSON.parse(request.body), fixture.request)
        return Response.json(fixture.response, { status: fixture.status })
      },
    })
    assert.deepEqual(await client(path, 'fixture-session', fixture.request), {
      status: fixture.status, body: fixture.response,
    })
  }
})

test('Merchant transport confines credentials to approved operations and caps replies', async () => {
  assert.throws(() => createCommerceClient('http://merchant.example'))
  assert.throws(() => createCommerceClient('https://merchant.example/v1'))
  const confirmation = { cookie: 'fixture', origin: 'https://market.example' }
  const client = createCommerceClient('https://merchant.example', {
    fetchRequest: async (url, request) => {
      assert.equal(url.pathname, '/v1/confirm/complete')
      assert.equal(request.headers.cookie, '__Host-commerce-confirm=fixture')
      assert.equal(request.headers.origin, confirmation.origin)
      assert.equal(request.headers.authorization, undefined)
      return new Response(' '.repeat(4097))
    },
  })
  await assert.rejects(client('https://another.example', 'fixture-session', {}), /Invalid Commerce operation/)
  await assert.rejects(client('/v1/market/session', null, {}, confirmation), /Invalid Commerce operation/)
  await assert.rejects(
    client('/v1/confirm/complete', null, { code: 'fixture', state: 'fixture' }, confirmation),
    /response body is too large/,
  )
})

test('Market contract read sends no credentials and requires the supported revision', async () => {
  for (const [status, payload, compatible] of [
    [200, {
      revision: 3, attachmentScopedReads: true, payerBindingFence: true,
      identifiedReceipts: true, identifiedCheckoutRetirement: true,
    }, true],
    [200, { revision: 3, attachmentScopedReads: true, payerBindingFence: true, identifiedReceipts: true }, false],
    [200, { revision: 3, attachmentScopedReads: true, payerBindingFence: true }, false],
    [200, { revision: 3, attachmentScopedReads: true }, false],
    [200, { revision: 2, attachmentScopedReads: true }, false],
    [200, { revision: '1' }, false],
    [404, { error: 'route_not_found' }, false],
    [503, { error: 'contract_unavailable' }, false],
  ]) {
    const read = createMarketContractReader('https://merchant.example', {
      fetchRequest: async (url, request) => {
        assert.equal(url.href, 'https://merchant.example/v1/market/contract')
        assert.equal(request.redirect, 'error')
        assert.equal(request.method, undefined)
        assert.equal(request.headers, undefined)
        assert.equal(request.body, undefined)
        return Response.json(payload, { status })
      },
    })
    assert.equal(await read(), compatible)
  }
})

test('Storefronts that require identified Offer proposals reject older ingress', async () => {
  const contract = {
    revision: 3, attachmentScopedReads: true, payerBindingFence: true,
    identifiedReceipts: true, identifiedCheckoutRetirement: true,
  }
  for (const supported of [true, false, undefined]) {
    const read = createMarketStorefrontContractReader('https://merchant.example', {
      fetchRequest: async () => Response.json({ ...contract, identifiedOfferProposals: supported }),
    })
    assert.equal(await read(), supported === true)
  }
})

test('Merchant error status survives an unreadable body without inventing a typed result', async () => {
  for (const [status, body] of [
    [429, 'x'.repeat(4097)],
    [403, '<html>Denied</html>'],
    [404, null],
    [503, new ReadableStream({ start(controller) { controller.error(new Error('truncated')) } })],
  ]) {
    const client = createCommerceClient('https://merchant.example', {
      fetchRequest: async () => new Response(body, { status }),
    })
    assert.deepEqual(await client('/v1/market/receipt', 'fixture-session', fixtures.market.missingReceipt.request), {
      status, body: { error: 'commerce_error_body_unavailable' },
    })
  }
})
