// Checking a name in its box of the list on the generator page (SPEC §6.5, ADR-53).
import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { tick } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ApiError, type CheckResult, type ListedName } from './api';
import { fixtures } from './fixtures';
import GeneratePage from './GeneratePage.svelte';

const entry = (name: string): ListedName => ({
  name,
  words: name.split(' ').map((text) => ({ text, keepable: true, included: false })),
});

/** A stand-in for `GET /api/check`: the test answers each request. */
function fakeChecks() {
  const requests: {
    name: string;
    answer: (result: CheckResult) => Promise<void>;
    fail: (error: unknown) => Promise<void>;
  }[] = [];
  const load = vi.fn((name: string) => {
    let resolve!: (result: CheckResult) => void;
    let reject!: (error: unknown) => void;
    const promise = new Promise<CheckResult>((res, rej) => {
      resolve = res;
      reject = rej;
    });
    const settled = async () => {
      for (let i = 0; i < 4; i++) await tick();
    };
    requests.push({
      name,
      async answer(result) {
        resolve(result);
        await settled();
      },
      async fail(error) {
        reject(error);
        await settled();
      },
    });
    return promise;
  });
  return { load, requests, last: () => requests.at(-1)! };
}

async function renderList(names = ['Pale Rust', 'Quiet Moon']) {
  const checks = fakeChecks();
  let list = names;
  const loadNames = vi.fn(async () => list.map(entry));
  const view = render(GeneratePage, {
    loadNames,
    loadCheck: checks.load,
    loadIdeas: async () => [],
    loadLevels: async () => [],
  });
  const showNames = async (next = list) => {
    list = next;
    await fireEvent.click(button('Show many names'));
    await tick();
  };
  await showNames();
  return { ...view, checks, showNames };
}

const button = (name: string) => screen.getByRole('button', { name });
const noButton = (name: string) => screen.queryByRole('button', { name });
const boxes = () => screen.getAllByTestId('name');
const box = (i = 0) => boxes()[i];
const moreInfo = (name: string) => screen.queryByRole('link', { name: `More info about ${name}` });
const said = () => screen.getByTestId('check-announcement');
const heading = () => within(screen.getByTestId('names')).getByRole('heading', { level: 2 });
const field = (name: string) => screen.getByRole('textbox', { name: `New name for ${name}` });

const press = async (name: string) => {
  await fireEvent.click(button(name));
  await tick();
};

async function edit(from: string, to: string) {
  await press(`Edit ${from}`);
  await fireEvent.input(field(from), { target: { value: to } });
}

const submit = async (from: string) => {
  await fireEvent.submit(field(from).closest('form')!);
  await tick();
  await tick();
};

const limited = (seconds: number) => new ApiError(429, 'rate_limited', 'too many', seconds);

beforeEach(() => vi.stubGlobal('scrollTo', vi.fn()));
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe('check in the list', () => {
  it.each([
    [fixtures.greenFull, 'Likely free', 'check'],
    [fixtures.amberFull, 'Used by small acts', 'alert'],
    [fixtures.redFull, 'Taken by a known band', 'cross'],
  ])('shows the verdict in the box, with words and an icon', async (result, words, icon) => {
    const { checks } = await renderList();
    expect(box()).toHaveTextContent('Not checked');
    await press('Check Pale Rust');

    expect(checks.load).toHaveBeenCalledExactlyOnceWith('Pale Rust');
    expect(box()).toHaveTextContent('Checking…');
    expect(box()).not.toHaveTextContent('Not checked');
    expect(noButton('Check Pale Rust')).toBeNull();

    await checks.last().answer(result);
    expect(box()).toHaveTextContent(words);
    expect(box().querySelector(`[data-icon="${icon}"]`)).not.toBeNull();
    expect(box()).not.toHaveTextContent(result.verdict.reason);
    expect(box()).not.toHaveTextContent('lower confidence');
    expect(moreInfo('Pale Rust')).toHaveAttribute('href', '/check/Pale%20Rust');
    expect(screen.getByRole('link', { name: 'Make a logo for Pale Rust' })).toHaveAttribute(
      'href',
      '/logo?name=Pale%20Rust',
    );
    expect(screen.queryByRole('link', { name: 'Make a logo for Quiet Moon' })).toBeNull();
    expect(said()).toHaveTextContent(`Pale Rust: ${words}.`);
    expect(box(1)).toHaveTextContent('Not checked');
  });

  it('moves the focus from Check into the box, then to More info', async () => {
    const { checks } = await renderList();
    button('Check Pale Rust').focus();
    await press('Check Pale Rust');
    expect(box()).toContainElement(document.activeElement as HTMLElement);
    await checks.last().answer(fixtures.greenFull);
    expect(moreInfo('Pale Rust')).toHaveFocus();
  });

  it('leaves the focus alone when it has gone elsewhere meanwhile', async () => {
    const { checks } = await renderList();
    await press('Check Pale Rust');
    button('Check Quiet Moon').focus();
    await checks.last().answer(fixtures.greenFull);
    expect(button('Check Quiet Moon')).toHaveFocus();
  });

  it('says how many are checked, and no longer that none is', async () => {
    const { checks } = await renderList();
    expect(heading()).toHaveTextContent('2 names, not checked yet');

    await press('Check Pale Rust');
    await checks.last().answer(fixtures.greenFull);
    expect(heading()).toHaveTextContent('2 names, 1 checked');
    expect(screen.getByTestId('names')).toHaveTextContent(
      'The others may be taken already: Check finds out.',
    );
    expect(screen.getByTestId('announcement')).not.toHaveTextContent('not checked');

    await press('Check Quiet Moon');
    await checks.last().answer(fixtures.redFull);
    expect(heading()).toHaveTextContent('2 names, all checked');
    expect(screen.getByTestId('names')).not.toHaveTextContent('may be taken');
  });

  it('marks lower confidence', async () => {
    const { checks } = await renderList();
    await press('Check Pale Rust');
    await checks.last().answer(fixtures.greenPartial);
    expect(box()).toHaveTextContent('Likely free');
    expect(box()).toHaveTextContent('lower confidence');
    expect(box()).not.toHaveTextContent('Discogs');
    expect(moreInfo('Pale Rust')).not.toBeNull();
    expect(said()).toHaveTextContent('Pale Rust: Likely free, lower confidence.');
  });

  it('says that a name could not be checked, and offers a new try', async () => {
    const { checks } = await renderList();
    await press('Check Pale Rust');
    await checks.last().answer(fixtures.none);
    expect(box()).toHaveTextContent("Couldn't be checked");
    expect(box()).not.toHaveTextContent(/free/i);
    expect(box().querySelector('[data-level]')).toBeNull();
    expect(moreInfo('Pale Rust')).not.toBeNull();
    expect(heading()).toHaveTextContent('not checked yet');
    expect(said()).toHaveTextContent("Pale Rust: Couldn't be checked.");

    await press('Try to check Pale Rust again');
    expect(checks.load).toHaveBeenCalledTimes(2);
    await checks.last().answer(fixtures.greenFull);
    expect(box()).toHaveTextContent('Likely free');
  });

  it.each([new TypeError('failed'), new ApiError(500, null, 'x', null)])(
    'says that a check failed, and tries again',
    async (error) => {
      const { checks } = await renderList();
      button('Check Pale Rust').focus();
      await press('Check Pale Rust');
      await checks.last().fail(error);
      expect(box()).toHaveTextContent("Couldn't check");
      expect(box()).not.toHaveTextContent(/free/i);
      expect(button('Try to check Pale Rust again')).toHaveFocus();
      expect(said()).toHaveTextContent("Pale Rust: Couldn't check.");

      await press('Try to check Pale Rust again');
      await checks.last().answer(fixtures.amberFull);
      expect(box()).toHaveTextContent('Used by small acts');
    },
  );

  it('counts down a wait, which every box and Generate share', async () => {
    vi.useFakeTimers();
    const { checks, showNames } = await renderList();
    await press('Check Pale Rust');
    await checks.last().fail(limited(42));

    expect(box()).toHaveTextContent('Too many new checks — try again in 42 s.');
    expect(said()).toHaveTextContent('Pale Rust: Too many new checks — try again in 42 s.');
    const retry = button('Try to check Pale Rust again');
    const other = button('Check Quiet Moon');
    for (const held of [retry, other, button('Generate a name')]) {
      expect(held).toHaveAttribute('aria-disabled', 'true');
      expect(held).toHaveAccessibleDescription('Too many new checks — try again in 42 s.');
      await fireEvent.click(held);
    }
    expect(checks.load).toHaveBeenCalledOnce();
    expect(box(1)).toHaveTextContent('Not checked');

    await vi.advanceTimersByTimeAsync(2_000);
    expect(box()).toHaveTextContent('try again in 40 s.');

    // Lists and Keep go on working, and the wait holds in the new list.
    expect(button('Show many names')).not.toHaveAttribute('aria-disabled');
    expect(button('Keep Moon')).not.toHaveAttribute('aria-disabled');
    await showNames(['Soft Iron']);
    expect(button('Check Soft Iron')).toHaveAttribute('aria-disabled', 'true');

    await vi.advanceTimersByTimeAsync(40_000);
    expect(button('Check Soft Iron')).not.toHaveAttribute('aria-disabled');
    await press('Check Soft Iron');
    expect(checks.load).toHaveBeenCalledTimes(2);
  });

  it('runs two checks at once, each answered in its box', async () => {
    const { checks } = await renderList();
    await press('Check Pale Rust');
    await press('Check Quiet Moon');
    const [first, second] = checks.requests;
    await second.answer(fixtures.redFull);
    expect(box(0)).toHaveTextContent('Checking…');
    expect(box(1)).toHaveTextContent('Taken by a known band');
    await first.answer(fixtures.greenFull);
    expect(box(0)).toHaveTextContent('Likely free');
    expect(box(1)).toHaveTextContent('Taken by a known band');
  });
});

describe('changing a name in the list', () => {
  it('checks the changed name, and undoing brings the generated one back', async () => {
    const { checks } = await renderList();
    await press('Check Pale Rust');
    await checks.last().answer(fixtures.redFull);

    await press('Edit Pale Rust');
    expect(field('Pale Rust')).toHaveValue('Pale Rust');
    expect(field('Pale Rust')).toHaveFocus();
    expect(field('Pale Rust')).toHaveAttribute('maxlength', '100');
    expect(box()).not.toHaveTextContent('Taken by a known band');

    await fireEvent.input(field('Pale Rust'), { target: { value: '  Pale Rusts ' } });
    await submit('Pale Rust');
    expect(checks.load).toHaveBeenLastCalledWith('Pale Rusts');
    expect(within(box()).getByRole('heading', { level: 3 })).toHaveTextContent('Pale Rusts');
    expect(box()).not.toHaveTextContent('Taken by a known band');
    expect(noButton('Keep Rust')).toBeNull();

    await checks.last().answer(fixtures.greenFull);
    expect(box()).toHaveTextContent('Likely free');
    expect(moreInfo('Pale Rusts')).toHaveAttribute('href', '/check/Pale%20Rusts');
    expect(moreInfo('Pale Rusts')).toHaveFocus();

    await press('Undo: back to Pale Rust');
    expect(within(box()).getByRole('heading', { level: 3 })).toHaveTextContent('Pale Rust');
    expect(box()).toHaveTextContent('Taken by a known band');
    expect(box()).not.toHaveTextContent('Likely free');
    expect(button('Keep Rust')).toBeInTheDocument();
    expect(button('Edit Pale Rust')).toHaveFocus();
    expect(noButton('Undo: back to Pale Rust')).toBeNull();
    expect(checks.load).toHaveBeenCalledTimes(2);
  });

  it('shows no verdict after an undo for a name that was never checked', async () => {
    const { checks } = await renderList();
    await edit('Pale Rust', 'Pale Dust');
    await submit('Pale Rust');
    await checks.last().answer(fixtures.greenFull);
    await press('Undo: back to Pale Rust');
    expect(box()).toHaveTextContent('Not checked');
    expect(box()).not.toHaveTextContent('Likely free');
  });

  it.each([
    ['Escape', () => fireEvent.keyDown(field('Pale Rust'), { key: 'Escape' })],
    ['Cancel', () => fireEvent.click(button('Cancel editing Pale Rust'))],
  ])('leaves the name as it was on %s', async (_, cancel) => {
    const { checks } = await renderList();
    await press('Check Pale Rust');
    await checks.last().answer(fixtures.greenFull);
    await edit('Pale Rust', 'Pale Dust');
    await cancel();
    await tick();

    expect(within(box()).getByRole('heading', { level: 3 })).toHaveTextContent('Pale Rust');
    expect(box()).toHaveTextContent('Likely free');
    expect(button('Edit Pale Rust')).toHaveFocus();
    expect(checks.load).toHaveBeenCalledOnce();
  });

  it('checks nothing for a blank name', async () => {
    const { checks } = await renderList();
    await edit('Pale Rust', '   ');
    expect(button('Check the new name for Pale Rust')).toHaveAttribute('aria-disabled', 'true');
    await submit('Pale Rust');
    expect(checks.load).not.toHaveBeenCalled();
    expect(field('Pale Rust')).toBeInTheDocument();
  });

  it('checks an unchanged name only if it is not checked', async () => {
    const { checks } = await renderList();
    await press('Edit Pale Rust');
    await submit('Pale Rust');
    expect(checks.load).toHaveBeenCalledExactlyOnceWith('Pale Rust');
    await checks.last().answer(fixtures.greenFull);

    await press('Edit Pale Rust');
    await submit('Pale Rust');
    expect(checks.load).toHaveBeenCalledOnce();
    expect(box()).toHaveTextContent('Likely free');
    expect(moreInfo('Pale Rust')).toHaveFocus();
  });

  it('shows the words of a 400 at the field, and keeps the name', async () => {
    const { checks } = await renderList();
    await edit('Pale Rust', '!!!');
    await submit('Pale Rust');
    await checks
      .last()
      .fail(new ApiError(400, 'nothing_to_compare', 'the name has no letters or digits', null));

    expect(field('Pale Rust')).toHaveValue('!!!');
    expect(field('Pale Rust')).toHaveFocus();
    expect(field('Pale Rust')).toHaveAttribute('aria-invalid', 'true');
    expect(field('Pale Rust')).toHaveAccessibleDescription('The name has no letters or digits.');
    await fireEvent.click(button('Cancel editing Pale Rust'));
    expect(within(box()).getByRole('heading', { level: 3 })).toHaveTextContent('Pale Rust');
    expect(box()).toHaveTextContent('Not checked');
  });

  it('drops a late answer for a name the box no longer shows', async () => {
    const { checks } = await renderList();
    await press('Check Pale Rust');
    await edit('Pale Rust', 'Pale Dust');
    await submit('Pale Rust');
    const [older, newer] = checks.requests;

    await older.answer(fixtures.redFull);
    expect(box()).toHaveTextContent('Checking…');
    expect(box()).not.toHaveTextContent('Taken by a known band');
    await newer.answer(fixtures.greenFull);
    expect(box()).toHaveTextContent('Likely free');

    await press('Undo: back to Pale Rust');
    expect(box()).toHaveTextContent('Not checked');
  });

  it.each([
    ['answer', (r: ReturnType<typeof fakeChecks>['requests'][0]) => r.answer(fixtures.redFull)],
    ['wait', (r: ReturnType<typeof fakeChecks>['requests'][0]) => r.fail(limited(42))],
  ])('drops a late %s after a new list, also for the same name', async (_, late) => {
    const { checks, showNames } = await renderList();
    await press('Check Pale Rust');
    await showNames(['Pale Rust']);
    await late(checks.last());
    expect(box()).toHaveTextContent('Not checked');
    expect(button('Check Pale Rust')).not.toHaveAttribute('aria-disabled');
    expect(button('Generate a name')).not.toHaveAttribute('aria-disabled');
    expect(said()).toHaveTextContent('');
  });
});

describe('Back to a list with checks', () => {
  it('brings back verdicts and changed names, and not a running check', async () => {
    const first = await renderList(['Pale Rust', 'Quiet Moon', 'Soft Iron']);
    await press('Check Pale Rust');
    await first.checks.last().answer(fixtures.greenPartial);
    await edit('Quiet Moon', 'Quiet Moons');
    await submit('Quiet Moon');
    await first.checks.last().answer(fixtures.redFull);
    await press('Check Soft Iron');
    const taken = JSON.parse(JSON.stringify(first.component.capture()));
    first.unmount();

    const checks = fakeChecks();
    const { component } = render(GeneratePage, {
      loadCheck: checks.load,
      loadIdeas: async () => [],
      loadLevels: async () => [],
    });
    component.restore(taken);
    await tick();

    expect(box(0)).toHaveTextContent('Likely free');
    expect(box(0)).toHaveTextContent('lower confidence');
    expect(within(box(1)).getByRole('heading', { level: 3 })).toHaveTextContent('Quiet Moons');
    expect(box(1)).toHaveTextContent('Taken by a known band');
    expect(box(2)).toHaveTextContent('Not checked');
    expect(heading()).toHaveTextContent('3 names, 2 checked');
    expect(screen.getByTestId('announcement')).not.toHaveTextContent('not checked');
    expect(checks.load).not.toHaveBeenCalled();

    await press('Undo: back to Quiet Moon');
    expect(box(1)).toHaveTextContent('Not checked');
  });

  it('takes a snapshot from before, without checks', async () => {
    const { component } = await renderList();
    const old = JSON.parse(JSON.stringify(component.capture()));
    delete old.boxes;
    component.restore(old);
    await tick();
    expect(box()).toHaveTextContent('Not checked');
    expect(button('Check Pale Rust')).toBeInTheDocument();
  });
});
