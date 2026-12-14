/** Submit the bound rating with the selected action. The generated host supplies the session. */
import { createComponentImplementation } from '@a2ui/react';
import { DataBindingSchema, dynamicString } from '@a2ui/web_core/v1_0';
import { z } from 'zod';

export default createComponentImplementation({
  name: 'Rating',
  schema: z.object({
    value: DataBindingSchema,
    actions: z.array(z.object({ name: z.string(), label: dynamicString() })),
  }),
}, ({ props, context }) => {
  // Do not submit an unresolved binding or substitute a default rating.
  const value = z.number().safeParse(props.value);
  if (!value.success) return null;
  return <div>
    <output>{value.data}</output>
    {props.actions.map(({ name, label }) => typeof label === 'string' && label && (
      <button key={name} type="button" onClick={() => {
        void context.dispatchAction({ name, context: { value: value.data } });
      }}>{label}</button>
    ))}
  </div>;
});
