import { Component, type ReactNode } from "react";

type Props = {
  children: ReactNode;
  /** The error goes away when it changes: another screen does not inherit it. */
  resetKey?: unknown;
  /** Drawn over the app, as the layer that failed was. */
  layer?: boolean;
  /** Another way out, besides trying again. */
  exit?: { label: string; onClick: () => void };
};

/** Keeps a screen that fails while it is drawn from blanking the whole app: it says so in its
 * place, with a way out. The data is saved by Rust when each thing is done, so nothing is lost. */
export class ErrorBoundary extends Component<Props, { failed: boolean }> {
  override state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  override componentDidUpdate(before: Props) {
    if (this.state.failed && before.resetKey !== this.props.resetKey) this.setState({ failed: false });
  }

  override render() {
    if (!this.state.failed) return this.props.children;
    const { exit } = this.props;
    return (
      <main className={`fatal${this.props.layer ? " layer" : ""}`} role="alert">
        <h1>Esta pantalla ha fallado</h1>
        <p>Lo que ya habías guardado sigue guardado.</p>
        <div className="row">
          <button type="button" className="btn btn-primary" onClick={() => this.setState({ failed: false })}>
            Reintentar
          </button>
          {exit && (
            <button type="button" className="btn-text" onClick={exit.onClick}>
              {exit.label}
            </button>
          )}
        </div>
      </main>
    );
  }
}
