// What a box of the list of names keeps (SPEC §6.5, ADR-53): a changed name and the answers of
// its checks. It is plain data, so that Back can bring it back.
import type { Verdict } from './api';

/** The part of a check's answer a box shows, with the exact name it is for. */
export type Answer = Pick<Verdict, 'level' | 'confidence'> & { name: string };

export interface NameBox {
  /** The name in the box if it isn't the generated one. */
  changed: string | null;
  answers: Answer[];
}

export const emptyBox = (): NameBox => ({ changed: null, answers: [] });

export const answerFor = (box: NameBox, name: string) => box.answers.find((a) => a.name === name);
