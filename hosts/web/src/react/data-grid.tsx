/** Presents a bound grid model and forwards row actions to the A2UI session. */
import { createComponentImplementation } from '@a2ui/react';
import { DataBindingSchema, dynamicString } from '@a2ui/web_core/v1_0';
import { Component, createRef } from 'react';
import { z } from 'zod';

const gridModel = z.object({
  title: z.string(),
  fields: z.array(z.object({ id: z.string(), label: z.string(), summary: z.boolean() })),
  rows: z.array(z.object({
    id: z.string(),
    label: z.string(),
    cells: z.array(z.object({ field_id: z.string(), text: z.string() })),
  })),
});

type GridModel = z.infer<typeof gridModel>;
type GridProps = {
  data: GridModel | undefined;
  actions: { name: string; label: string }[];
  onAction: (name: string, rowId: string) => void;
};
type FocusSnapshot = { button: Element; rowId: string; action: string } | null;
const TABLE_MIN_WIDTH = 640;

class GridView extends Component<GridProps, { wide: boolean }, FocusSnapshot> {
  state = { wide: false };
  private grid = createRef<HTMLDivElement>();
  private observer?: ResizeObserver;

  componentDidMount() {
    this.observer = new ResizeObserver(([entry]) => {
      const wide = entry.contentRect.width >= TABLE_MIN_WIDTH;
      this.setState(previous => wide === previous.wide ? null : { wide });
    });
    this.observer.observe(this.grid.current!);
  }

  componentWillUnmount() {
    this.observer?.disconnect();
  }

  getSnapshotBeforeUpdate(): FocusSnapshot {
    // Capture before React can replace the table or remove the focused row.
    const grid = this.grid.current!;
    const button = grid.ownerDocument.activeElement;
    if (!button || !grid.contains(button)) return null;
    const rowId = button.getAttribute('data-grid-row');
    const action = button.getAttribute('data-grid-action');
    return rowId === null || action === null ? null : { button, rowId, action };
  }

  componentDidUpdate(_props: GridProps, _state: { wide: boolean }, focus: FocusSnapshot) {
    if (!focus) return;
    const grid = this.grid.current!;
    const { activeElement, body } = grid.ownerDocument;
    // Keep focus in place when possible, and never steal it from another control.
    if (activeElement === focus.button || (activeElement && activeElement !== body)) return;
    const replacement = Array.from(grid.querySelectorAll<HTMLButtonElement>('button[data-grid-action]'))
      .find(button => button.dataset.gridRow === focus.rowId && button.dataset.gridAction === focus.action);
    (replacement ?? grid).focus();
  }

  private rowActions(row: GridModel['rows'][number]) {
    return <div className="tertium-data-grid__actions">
      {this.props.actions.map(({ name, label }) => (
        <button key={name} className="tertium-data-grid__action" type="button"
          data-grid-row={row.id} data-grid-action={name} aria-label={`${label}: ${row.label}`}
          onClick={() => this.props.onAction(name, row.id)}>{label}</button>
      ))}
    </div>;
  }

  render() {
    const { data, actions } = this.props;
    return <div ref={this.grid} className="tertium-data-grid" role="group" aria-label={data?.title} tabIndex={-1}>
      {data && (this.state.wide ? this.renderTable(data, actions.length > 0) : this.renderCards(data, actions.length > 0))}
    </div>;
  }

  private renderTable({ title, fields, rows }: GridModel, hasActions: boolean) {
    return <table className="tertium-data-grid__table">
      <caption className="tertium-data-grid__title">{title}</caption>
      <thead><tr>
        <td />
        {fields.map(field => <th key={field.id} scope="col">{field.label}</th>)}
        {hasActions && <td />}
      </tr></thead>
      <tbody>{rows.map(row => {
        const cells = new Map(row.cells.map(cell => [cell.field_id, cell.text]));
        return <tr key={row.id}>
          <th scope="row">{row.label}</th>
          {fields.map(field => <td key={field.id}>{cells.get(field.id)}</td>)}
          {hasActions && <td>{this.rowActions(row)}</td>}
        </tr>;
      })}</tbody>
    </table>;
  }

  private renderCards({ title, fields, rows }: GridModel, hasActions: boolean) {
    const summary = fields.filter(field => field.summary);
    return <>
      <div className="tertium-data-grid__title">{title}</div>
      <ul className="tertium-data-grid__cards" role="list">{rows.map(row => {
        const cells = new Map(row.cells.map(cell => [cell.field_id, cell.text]));
        return <li key={row.id} className="tertium-data-grid__card">
          <div className="tertium-data-grid__row-label">{row.label}</div>
          {summary.length > 0 && <dl className="tertium-data-grid__summary">
            {summary.map(field => <div key={field.id}>
              <dt>{field.label}</dt><dd>{cells.get(field.id)}</dd>
            </div>)}
          </dl>}
          {hasActions && this.rowActions(row)}
        </li>;
      })}</ul>
    </>;
  }
}

/** Register this entry in the built-in Tertium catalog. Row IDs are model strings, not component IDs. */
export default createComponentImplementation({
  name: 'DataGrid',
  schema: z.object({
    data: DataBindingSchema,
    actions: z.array(z.object({ name: z.string(), label: dynamicString() })),
  }),
}, ({ props, context }) => {
  const data = gridModel.safeParse(props.data);
  // A bound label may not have resolved yet. Offer only actions with a usable label.
  const actions = props.actions.flatMap(({ name, label }) =>
    typeof label === 'string' && label.trim() !== '' ? [{ name, label }] : []);
  return <GridView data={data.success ? data.data : undefined} actions={actions}
    onAction={(name, row_id) => { void context.dispatchAction({ name, context: { row_id } }); }} />;
});
