// Declaración mínima del módulo de Plotly, que no trae tipos.
// Autor: Luis Oyanader C + Claude
// Fecha: 2026-11-29

declare module 'plotly.js-dist-min' {
  const Plotly: {
    newPlot(el: HTMLElement, data: unknown[], layout?: unknown, config?: unknown): Promise<unknown>;
  };
  export default Plotly;
}
