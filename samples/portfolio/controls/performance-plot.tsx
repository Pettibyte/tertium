/** Draws a read-only bound series. The page supplies the accessible equivalent. */
import { createComponentImplementation } from '@a2ui/react';
import { DataBindingSchema } from '@a2ui/web_core/v1_0';
import { z } from 'zod';
import './performance-plot.css';

const seriesModel = z.array(z.object({ x: z.number().finite(), y: z.number().finite() }));
const WIDTH = 640;
const HEIGHT = 200;
const INSET = 8;

function fraction(value: number, min: number, max: number): number {
  if (min === max) return 0.5;
  const span = max - min;
  // A range spanning large values of opposite signs can overflow even with finite inputs.
  if (!Number.isFinite(span)) return (value / 2 - min / 2) / (max / 2 - min / 2);
  return (value - min) / span;
}

/** Connect portfolio points in model order. */
export default createComponentImplementation({
  name: 'PerformancePlot',
  schema: z.object({ points: DataBindingSchema }),
}, ({ props }) => {
  const series = seriesModel.safeParse(props.points);
  if (!series.success || series.data.length === 0) return null;
  const points = series.data;
  let minX = points[0].x;
  let maxX = minX;
  let minY = points[0].y;
  let maxY = minY;
  for (const { x, y } of points) {
    minX = Math.min(minX, x);
    maxX = Math.max(maxX, x);
    minY = Math.min(minY, y);
    maxY = Math.max(maxY, y);
  }

  return <svg className="tertium-performance-plot" aria-hidden="true" focusable="false"
    viewBox={`0 0 ${WIDTH} ${HEIGHT}`} preserveAspectRatio="none">
    {minX === maxX && minY === maxY
      ? <circle className="tertium-performance-plot__point" cx={WIDTH / 2} cy={HEIGHT / 2} r={4} />
      : <polyline className="tertium-performance-plot__line" points={points.map(({ x, y }) => {
        const px = INSET + fraction(x, minX, maxX) * (WIDTH - 2 * INSET);
        const py = HEIGHT - INSET - fraction(y, minY, maxY) * (HEIGHT - 2 * INSET);
        return `${px},${py}`;
      }).join(' ')} />}
  </svg>;
});
