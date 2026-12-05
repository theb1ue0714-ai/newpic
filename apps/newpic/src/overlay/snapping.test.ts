import { describe, expect, it } from 'vitest';
import { rankCandidateAtPoint, snapFreeRect } from './snapping';

describe('smart boundary snapping', () => {
  const candidates = [{ x: 10, y: 20, width: 100, height: 80 }, { x: 25, y: 35, width: 40, height: 30 }];

  it('selects the tightest nested candidate at a point', () => {
    expect(rankCandidateAtPoint({ x: 30, y: 40 }, candidates)).toEqual(candidates[1]);
  });

  it('snaps nearby edges but never an edge beyond the threshold', () => {
    expect(snapFreeRect({ x: 13, y: 17, width: 94, height: 86 }, candidates, 8).rect).toEqual(candidates[0]);
    expect(snapFreeRect({ x: 0, y: 0, width: 121, height: 111 }, candidates, 8).rect).toEqual({ x: 0, y: 0, width: 121, height: 111 });
  });

  it('uses the candidate for a click and preserves raw geometry with Alt', () => {
    const raw = { x: 30, y: 40, width: 1, height: 1 };
    expect(snapFreeRect(raw, candidates, 8, false, { x: 30, y: 40 }).rect).toEqual(candidates[1]);
    expect(snapFreeRect(raw, candidates, 8, true, { x: 30, y: 40 }).rect).toEqual(raw);
  });
});
