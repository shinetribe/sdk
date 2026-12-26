export interface OfferCardView {
  id: string
  title: string
  sellerLabel: string
  priceLabel: string
  details?: string
}

export interface CartLineView {
  id: string
  title: string
  quantity: number
  lineTotalLabel: string
}

export type CheckoutState = 'idle' | 'submitting' | 'uncertain' | 'paid' | 'rejected'

export interface CheckoutStatusView {
  state: CheckoutState
  message: string
  reference?: string
}

export interface ReceiptLineView {
  id: string
  title: string
  sellerLabel: string
  quantity: number
  amountLabel: string
  returnWindowLabel?: string
}

export interface ReceiptView {
  reference: string
  lines: readonly ReceiptLineView[]
  totalLabel: string
}

export interface CashRoot {
  get(): HTMLElement[]
  get(index: number): HTMLElement | undefined
}

export interface DonutBase {
  init(template?: string): CashRoot
}

export type SatoriDonutConstructor = new (...args: never[]) => DonutBase

export interface SatoriRuntime<TDonut extends SatoriDonutConstructor> {
  Donut: TDonut
  html(strings: TemplateStringsArray, ...values: string[]): string
}

export interface OfferCardConfig {
  offer: OfferCardView
  onAdd: (offerId: string) => void
}

export interface CartConfig {
  lines: readonly CartLineView[]
  totalLabel: string
  onCheckout: (lines: readonly CartLineView[]) => void
}

export interface CheckoutStatusConfig {
  status: CheckoutStatusView
  onRecover?: (reference: string) => void
}

export interface ReceiptConfig {
  receipt: ReceiptView
}

export type ConfiguredSatoriDonut<
  TDonut extends SatoriDonutConstructor,
  TConfig,
> = InstanceType<TDonut> & { config(value: TConfig): void }

export interface CommerceSatoriComponents<TDonut extends SatoriDonutConstructor> {
  MarketOfferCard: new (...args: ConstructorParameters<TDonut>) => ConfiguredSatoriDonut<TDonut, OfferCardConfig>
  MarketCartSummary: new (...args: ConstructorParameters<TDonut>) => ConfiguredSatoriDonut<TDonut, CartConfig>
  MarketCheckoutStatus: new (...args: ConstructorParameters<TDonut>) => ConfiguredSatoriDonut<TDonut, CheckoutStatusConfig>
  MarketReceiptSummary: new (...args: ConstructorParameters<TDonut>) => ConfiguredSatoriDonut<TDonut, ReceiptConfig>
}

export function createCommerceSatoriComponents<TDonut extends SatoriDonutConstructor>(
  runtime: SatoriRuntime<TDonut>,
): CommerceSatoriComponents<TDonut> {
  // TypeScript requires `any[]` for a dynamically extended constructor. Keep
  // that erasure local; callers see the host's concrete Donut type.
  type DynamicDonutConstructor = new (...args: any[]) => DonutBase
  const DynamicDonut = runtime.Donut as unknown as DynamicDonutConstructor

  class MarketOfferCard extends DynamicDonut {
    private value: OfferCardConfig | undefined
    private root: Element | undefined

    public constructor(...args: any[]) {
      super(...args)
    }

    public config(value: OfferCardConfig) {
      this.value = value
      this.render()
    }

    public init(template?: string) {
      const result = super.init(runtime.html`
        <article class="commerce-card rounded-[var(--commerce-radius)] border border-[var(--commerce-border)] bg-[var(--commerce-surface)] p-4 text-[var(--commerce-text)]">
          <h2 class="commerce-title text-lg font-semibold"></h2>
          <p class="commerce-seller mt-1 text-sm text-[var(--commerce-muted)]"></p>
          <p class="commerce-details mt-3 text-sm"></p>
          <div class="mt-4 flex items-center justify-between gap-4">
            <span class="commerce-price font-semibold"></span>
            <button class="commerce-add rounded-[var(--commerce-radius)] bg-[var(--commerce-accent)] px-4 py-2 font-semibold text-white focus-visible:outline focus-visible:outline-2" type="button" disabled>Add to cart</button>
          </div>
        </article>
      `)
      this.root = result.get(0)
      this.root?.querySelector('.commerce-add')?.addEventListener('click', () => {
        if (this.value) this.value.onAdd(this.value.offer.id)
      })
      this.render()
      return result
    }

    private render() {
      if (!this.root || !this.value) return
      const { offer } = this.value
      this.root.querySelector('.commerce-title')!.textContent = offer.title
      this.root.querySelector('.commerce-seller')!.textContent = offer.sellerLabel
      this.root.querySelector('.commerce-details')!.textContent = offer.details ?? ''
      this.root.querySelector('.commerce-price')!.textContent = offer.priceLabel
      const add = this.root.querySelector('.commerce-add')
      if (add instanceof HTMLButtonElement) add.disabled = false
    }
  }

  class MarketCartSummary extends DynamicDonut {
    private value: CartConfig | undefined
    private root: Element | undefined

    public constructor(...args: any[]) {
      super(...args)
    }

    public config(value: CartConfig) {
      this.value = value
      this.render()
    }

    public init(template?: string) {
      const result = super.init(runtime.html`
        <section class="commerce-cart rounded-[var(--commerce-radius)] border border-[var(--commerce-border)] bg-[var(--commerce-surface)] p-5 text-[var(--commerce-text)]" aria-labelledby="commerce-cart-heading">
          <h2 id="commerce-cart-heading" class="text-xl font-semibold">Your cart</h2>
          <ul class="commerce-lines mt-4 space-y-3"></ul>
          <p class="commerce-total mt-5 border-t border-[var(--commerce-border)] pt-4 font-semibold"></p>
          <button class="commerce-checkout mt-4 w-full rounded-[var(--commerce-radius)] bg-[var(--commerce-accent)] px-4 py-3 font-semibold text-white focus-visible:outline focus-visible:outline-2" type="button" disabled>Continue to checkout</button>
        </section>
      `)
      this.root = result.get(0)
      this.root?.querySelector('.commerce-checkout')?.addEventListener('click', () => {
        if (this.value?.lines.length) this.value.onCheckout(this.value.lines)
      })
      this.render()
      return result
    }

    private render() {
      if (!this.root || !this.value) return
      const list = this.root.querySelector('.commerce-lines')
      const total = this.root.querySelector('.commerce-total')
      const checkout = this.root.querySelector('.commerce-checkout')
      if (!list || !total || !(checkout instanceof HTMLButtonElement)) return

      list.replaceChildren()
      for (const line of this.value.lines) {
        const row = document.createElement('li')
        row.className = 'flex items-start justify-between gap-4'
        const label = document.createElement('span')
        label.textContent = `${line.title} × ${line.quantity}`
        const amount = document.createElement('span')
        amount.className = 'shrink-0'
        amount.textContent = line.lineTotalLabel
        row.append(label, amount)
        list.append(row)
      }
      total.textContent = this.value.totalLabel
      checkout.disabled = this.value.lines.length === 0
      checkout.classList.toggle('cursor-not-allowed', checkout.disabled)
      checkout.classList.toggle('opacity-50', checkout.disabled)
    }
  }

  class MarketCheckoutStatus extends DynamicDonut {
    private value: CheckoutStatusConfig | undefined
    private root: Element | undefined

    public constructor(...args: any[]) {
      super(...args)
    }

    public config(value: CheckoutStatusConfig) {
      this.value = value
      this.render()
    }

    public init(template?: string) {
      const result = super.init(runtime.html`
        <section class="commerce-checkout-status rounded-[var(--commerce-radius)] border border-[var(--commerce-border)] bg-[var(--commerce-surface)] p-5 text-[var(--commerce-text)]" aria-live="polite" role="status">
          <p class="commerce-status-message"></p>
          <button class="commerce-recover mt-4 rounded-[var(--commerce-radius)] border border-[var(--commerce-border)] px-4 py-2 font-semibold" type="button" hidden>Check purchase status</button>
        </section>
      `)
      this.root = result.get(0)
      this.root?.querySelector('.commerce-recover')?.addEventListener('click', () => {
        const { status, onRecover } = this.value ?? {}
        if (status?.state === 'uncertain' && status.reference && onRecover) {
          onRecover(status.reference)
        }
      })
      this.render()
      return result
    }

    private render() {
      if (!this.root || !this.value) return
      const message = this.root.querySelector('.commerce-status-message')
      const recover = this.root.querySelector('.commerce-recover')
      if (!message || !(recover instanceof HTMLButtonElement)) return
      message.textContent = this.value.status.message
      recover.hidden = this.value.status.state !== 'uncertain' ||
        !this.value.status.reference || !this.value.onRecover
    }
  }

  class MarketReceiptSummary extends DynamicDonut {
    private value: ReceiptConfig | undefined
    private root: Element | undefined

    public constructor(...args: any[]) {
      super(...args)
    }

    public config(value: ReceiptConfig) {
      this.value = value
      this.render()
    }

    public init(template?: string) {
      const result = super.init(runtime.html`
        <section class="commerce-receipt rounded-[var(--commerce-radius)] border border-[var(--commerce-border)] bg-[var(--commerce-surface)] p-5 text-[var(--commerce-text)]" aria-labelledby="commerce-receipt-heading">
          <h2 id="commerce-receipt-heading" class="text-xl font-semibold">Purchase receipt</h2>
          <p class="commerce-reference mt-2 text-sm text-[var(--commerce-muted)]"></p>
          <ul class="commerce-receipt-lines mt-4 space-y-3"></ul>
          <p class="commerce-receipt-total mt-5 border-t border-[var(--commerce-border)] pt-4 font-semibold"></p>
        </section>
      `)
      this.root = result.get(0)
      this.render()
      return result
    }

    private render() {
      if (!this.root || !this.value) return
      const reference = this.root.querySelector('.commerce-reference')
      const list = this.root.querySelector('.commerce-receipt-lines')
      const total = this.root.querySelector('.commerce-receipt-total')
      if (!reference || !list || !total) return

      reference.textContent = `Reference: ${this.value.receipt.reference}`
      list.replaceChildren()
      for (const line of this.value.receipt.lines) {
        const row = document.createElement('li')
        row.className = 'flex items-start justify-between gap-4'
        const description = document.createElement('span')
        description.className = 'min-w-0'
        description.textContent = `${line.title} · ${line.sellerLabel} × ${line.quantity}`
        if (line.returnWindowLabel) {
          const returnWindow = document.createElement('span')
          returnWindow.className = 'mt-1 block text-sm text-[var(--commerce-muted)]'
          returnWindow.textContent = line.returnWindowLabel
          description.append(returnWindow)
        }
        const amount = document.createElement('span')
        amount.className = 'shrink-0'
        amount.textContent = line.amountLabel
        row.append(description, amount)
        list.append(row)
      }
      total.textContent = this.value.receipt.totalLabel
    }
  }

  return {
    MarketOfferCard,
    MarketCartSummary,
    MarketCheckoutStatus,
    MarketReceiptSummary,
  } as unknown as CommerceSatoriComponents<TDonut>
}
