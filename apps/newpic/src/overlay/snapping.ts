import type { Rect } from './selection';

export interface Point { x: number; y: number }
export interface SnapResult { rect: Rect; candidate?: Rect; snapped: boolean }

const area = (rect: Rect) => rect.width * rect.height;
const contains = (rect: Rect, point: Point) => point.x >= rect.x && point.x <= rect.x + rect.width && point.y >= rect.y && point.y <= rect.y + rect.height;

export function rankCandidateAtPoint(point: Point, candidates: readonly Rect[]): Rect | undefined {
  return candidates.filter(candidate => contains(candidate, point)).sort((a, b) => area(a) - area(b) || a.x - b.x || a.y - b.y)[0];
}

export function snapFreeRect(raw: Rect, candidates: readonly Rect[], threshold = 8, disabled = false, pointer?: Point): SnapResult {
  if (disabled || candidates.length === 0) return { rect: raw, snapped: false };
  const clickCandidate = raw.width <= 4 && raw.height <= 4 && pointer ? rankCandidateAtPoint(pointer, candidates) : undefined;
  if (clickCandidate) return { rect: clickCandidate, candidate: clickCandidate, snapped: true };

  let left = raw.x, top = raw.y, right = raw.x + raw.width, bottom = raw.y + raw.height;
  const nearest = (value: number, edges: number[]) => edges.map(edge => ({ edge, distance: Math.abs(edge - value) })).filter(item => item.distance <= threshold).sort((a, b) => a.distance - b.distance || a.edge - b.edge)[0]?.edge;
  const horizontal = candidates.flatMap(candidate => [candidate.x, candidate.x + candidate.width]);
  const vertical = candidates.flatMap(candidate => [candidate.y, candidate.y + candidate.height]);
  left = nearest(left, horizontal) ?? left;
  right = nearest(right, horizontal) ?? right;
  top = nearest(top, vertical) ?? top;
  bottom = nearest(bottom, vertical) ?? bottom;
  if (right <= left || bottom <= top) return { rect: raw, snapped: false };
  const rect = { x: left, y: top, width: right - left, height: bottom - top };
  const snapped = rect.x !== raw.x || rect.y !== raw.y || rect.width !== raw.width || rect.height !== raw.height;
  return { rect, candidate: pointer ? rankCandidateAtPoint(pointer, candidates) : undefined, snapped };
}
