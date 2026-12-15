/** A headless Brave page driven over the DevTools protocol (cdp.mjs). */
export interface Browser {
  send(method: string, params?: object): Promise<any>;
  ev(expression: string): Promise<any>;
  sleep(ms: number): Promise<void>;
  mouse(type: string, x: number, y: number, extra?: object): Promise<any>;
  click(x: number, y: number): Promise<void>;
  shot(file?: string): Promise<number>;
  close(): void;
}

export function launch(url: string, options?: { width?: number; height?: number }): Promise<Browser>;
