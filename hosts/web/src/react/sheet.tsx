/** A controlled sheet. Native dialog owns modality and focus; Rust owns dismissal. */
import { createComponentImplementation } from '@a2ui/react';
import { componentId, dynamicBoolean, dynamicString } from '@a2ui/web_core/v1_0';
import { useLayoutEffect, useRef } from 'react';
import { z } from 'zod';

/** Render any catalog child in a modal bottom or side sheet. */
export default createComponentImplementation({
  name: 'Sheet',
  schema: z.object({
    open: dynamicBoolean(), dismissible: dynamicBoolean(), title: dynamicString(),
    dismiss: z.object({ name: z.string(), label: dynamicString() }), child: componentId(),
  }),
}, ({ props, context, buildChild }) => {
  const ref = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    // React can remove the dialog before native close restores focus. Follow shadow hosts.
    const dialog = ref.current;
    if (!dialog || !props.open) return;
    let invoker = dialog.ownerDocument.activeElement;
    while (invoker?.shadowRoot?.activeElement) invoker = invoker.shadowRoot.activeElement;
    dialog.showModal();
    return () => {
      dialog.close();
      if (invoker instanceof HTMLElement && invoker.isConnected) invoker.focus();
    };
  }, [props.open]);

  function requestDismiss() {
    // Never close locally: outstanding storage work can veto dismissal.
    if (props.dismissible) void context.dispatchAction({ name: props.dismiss.name, context: {} });
  }

  if (!props.open) return null;
  return <dialog ref={ref} className="tertium-sheet" aria-label={props.title}
    onCancel={event => { event.preventDefault(); requestDismiss(); }}
    onClick={event => {
      // Only the backdrop is outside the bounds of the dialog itself.
      if (event.target !== event.currentTarget) return;
      const box = event.currentTarget.getBoundingClientRect();
      if (event.clientX < box.left || event.clientX >= box.right ||
          event.clientY < box.top || event.clientY >= box.bottom) requestDismiss();
    }}>
    <header><h2>{props.title}</h2>
      <button type="button" disabled={!props.dismissible} onClick={requestDismiss}>{props.dismiss.label}</button>
    </header>
    {buildChild(props.child)}
  </dialog>;
});
