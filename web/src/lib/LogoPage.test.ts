import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { GROOVE, fakeEngine, picture } from './logo/fake';
import LogoPage from './LogoPage.svelte';

/** Lets the page ask and the fake answer until nothing is left to do. */
const settle = () => new Promise((resolve) => setTimeout(resolve));

async function show(props: Record<string, unknown> = {}, engine = fakeEngine()) {
  const navigate = vi.fn();
  const view = render(LogoPage, { navigate, createEngine: engine.create, ...props });
  await settle();
  return { ...view, navigate, engine };
}

const six = (name: string) =>
  screen.getAllByRole('img', { name: new RegExp(`^${name}, \\w+, logo \\d of 6$`) });
const whats = (name: string) => six(name).map((image) => picture(image).what);
const nameField = () => screen.getByLabelText('Band name');
const slider = () => screen.getByLabelText('From readable to extreme');
const button = (name: string) => screen.getByRole('button', { name });
/** What the page says about the six; the downloads have a line of their own below. */
const status = () => screen.getAllByRole('status')[0];

async function type(name: string) {
  await fireEvent.input(nameField(), { target: { value: name } });
  await fireEvent.click(button('Draw'));
  await settle();
}

/** Thirteen styles, `s0` to `s12`. */
const MANY = Array.from({ length: 13 }, (_, i) => ({ id: `s${i}`, name: `Style${i}` }));
const row = () => screen.getByTestId('styles');
const radio = (name: string) =>
  within(row()).getByRole('radio', { name: new RegExp(`\\b${name}$`) });

/** Gives the row of styles a size, which jsdom doesn't: 300 wide, a tile of 100 every 110. */
function layOut() {
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(300);
  vi.spyOn(HTMLElement.prototype, 'offsetWidth', 'get').mockReturnValue(100);
  vi.spyOn(HTMLElement.prototype, 'offsetLeft', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    return 110 * [...(this.parentElement?.children ?? [])].indexOf(this);
  });
}
/** Where the row stands with a style in its middle. */
const middle = (index: number) => 110 * index - 100;

describe('LogoPage', () => {
  it('draws six logos of a typed name, one of them large on black and white', async () => {
    const { navigate } = await show();
    expect(screen.queryByRole('img')).not.toBeInTheDocument();

    await type('  Morra ');

    expect(whats('Morra')).toEqual([0, 1, 2, 3, 4, 5].map((seed) => `Morra|groove|${seed}|0.5`));
    expect(navigate).toHaveBeenCalledExactlyOnceWith(
      '/logo?name=Morra&style=groove&seed=0&slider=50',
      { push: true },
    );
    const large = screen.getByTestId('large');
    const black = within(large).getByRole('img', { name: 'Morra, Groove, on black' });
    const white = within(large).getByRole('img', { name: 'Morra, Groove, on white' });
    expect(picture(black)).toEqual({ ink: 'white', what: 'Morra|groove|0|0.5' });
    expect(picture(white)).toEqual({ ink: 'black', what: 'Morra|groove|0|0.5' });
    expect(status()).toHaveTextContent('Six logos of Morra are drawn.');
    // With one style there is nothing to choose.
    expect(screen.queryByTestId('styles')).not.toBeInTheDocument();
  });

  it('shows what the URL asks for and draws the chosen logo first', async () => {
    const { engine, navigate } = await show({ name: 'Morra', seed: 8, slider: 80 });

    expect(engine.requests[0]).toMatchObject({ seed: 8, slider: 0.8 });
    expect(whats('Morra')[0]).toBe('Morra|groove|6|0.8');
    expect(nameField()).toHaveValue('Morra');
    expect(slider()).toHaveValue('80');
    expect(screen.getByRole('button', { name: 'Morra, Groove, logo 3 of 6' })).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    expect(navigate).not.toHaveBeenCalled();
  });

  it('shows another logo large when it is chosen, without drawing again', async () => {
    const { engine, navigate } = await show({ name: 'Morra' });

    await fireEvent.click(button('Morra, Groove, logo 4 of 6'));
    await settle();

    const large = screen.getByTestId('large');
    expect(picture(within(large).getAllByRole('img')[0]).what).toBe('Morra|groove|3|0.5');
    expect(engine.requests).toHaveLength(6);
    expect(navigate).toHaveBeenLastCalledWith('/logo?name=Morra&style=groove&seed=3&slider=50', {
      push: false,
    });
  });

  it('draws six more as a new history entry, and Back brings the six before', async () => {
    const { navigate, rerender } = await show({ name: 'Morra' });

    await fireEvent.click(button('Six more'));
    await settle();
    expect(whats('Morra')).toEqual([6, 7, 8, 9, 10, 11].map((s) => `Morra|groove|${s}|0.5`));
    expect(navigate).toHaveBeenLastCalledWith('/logo?name=Morra&style=groove&seed=6&slider=50', {
      push: true,
    });

    // The URL follows, and then Back.
    await rerender({ seed: 6 });
    await rerender({ seed: 0 });
    await settle();
    expect(whats('Morra')[0]).toBe('Morra|groove|0|0.5');
  });

  it('offers the styles as pictures of the name once there are two', async () => {
    const engine = fakeEngine({ styles: [GROOVE, { id: 'thorn', name: 'Thorn' }] });
    const { navigate } = await show({ name: 'Morra' }, engine);

    const styles = screen.getByTestId('styles');
    expect(picture(within(styles).getByRole('img', { name: 'Morra in Thorn' })).what).toBe(
      'Morra|thorn|0|0.5',
    );
    await fireEvent.click(within(styles).getByRole('radio', { name: /Thorn/ }));
    await settle();

    expect(whats('Morra')[5]).toBe('Morra|thorn|5|0.5');
    expect(six('Morra')[0]).toHaveAccessibleName('Morra, Thorn, logo 1 of 6');
    expect(navigate).toHaveBeenLastCalledWith('/logo?name=Morra&style=thorn&seed=0&slider=50', {
      push: false,
    });
  });

  describe('with more styles than fit', () => {
    afterEach(() => {
      vi.restoreAllMocks();
      vi.unstubAllGlobals();
    });

    it('brings the style of a link into view, and of Back', async () => {
      layOut();
      const { rerender } = await show({ name: 'Morra', style: 's9' }, fakeEngine({ styles: MANY }));
      expect(radio('Style9')).toBeChecked();
      expect(row().scrollLeft).toBe(middle(9));

      await rerender({ style: 's4' });
      expect(radio('Style4')).toBeChecked();
      expect(row().scrollLeft).toBe(middle(4));

      // Swiped away, and then back to six other logos in the same style.
      row().scrollLeft = 1000;
      await rerender({ seed: 6 });
      expect(row().scrollLeft).toBe(middle(4));
    });

    it('brings a clicked style into view', async () => {
      layOut();
      await show({ name: 'Morra' }, fakeEngine({ styles: MANY }));
      await fireEvent.click(radio('Style3'));
      expect(row().scrollLeft).toBe(middle(3));
    });

    it('is one group of radio buttons, and brings the one an arrow key chose into view', async () => {
      layOut();
      const { navigate } = await show({ name: 'Morra', style: 's5' }, fakeEngine({ styles: MANY }));
      const all = within(screen.getByRole('group', { name: 'Style' })).getAllByRole('radio');
      expect(all).toHaveLength(13);
      expect(new Set(all.map((one) => one.getAttribute('name')))).toEqual(new Set(['logo-style']));

      // What a browser does for an arrow key, which jsdom doesn't.
      const next = radio('Style6') as HTMLInputElement;
      next.focus();
      next.checked = true;
      await fireEvent.change(next);
      await settle();

      expect(row().scrollLeft).toBe(middle(6));
      expect(next).toHaveFocus();
      expect(whats('Morra')[0]).toBe('Morra|s6|0|0.5');
      expect(navigate).toHaveBeenLastCalledWith('/logo?name=Morra&style=s6&seed=0&slider=50', {
        push: false,
      });
    });

    it('marks the chosen style with a check, not by colour alone', async () => {
      await show({ name: 'Morra', style: 's2' }, fakeEngine({ styles: MANY }));
      const marked = () =>
        [...row().children].filter((tile) => tile.querySelector('[data-icon="check"]'));
      expect(marked()).toEqual([radio('Style2').closest('label')]);

      await fireEvent.click(radio('Style3'));
      expect(marked()).toEqual([radio('Style3').closest('label')]);
    });

    it('draws a picture out of view once it comes into view, after the six logos', async () => {
      let report: (entries: { target: Element; isIntersecting: boolean }[]) => void = () => {};
      const watched: Element[] = [];
      vi.stubGlobal(
        'IntersectionObserver',
        class {
          constructor(callback: typeof report) {
            report = callback;
          }
          observe(tile: Element) {
            watched.push(tile);
          }
          disconnect() {}
        },
      );
      const engine = fakeEngine({ styles: MANY, held: true });
      await show({ name: 'Morra' }, engine);
      const answerAll = async () => {
        while (engine.pending) {
          engine.answer();
          await settle();
        }
      };
      expect(watched).toHaveLength(13);
      report(watched.map((target, i) => ({ target, isIntersecting: i < 3 })));
      await answerAll();

      const asked = () => engine.requests.map(({ style, seed }) => `${style}|${seed}`);
      const six = [0, 1, 2, 3, 4, 5].map((seed) => `s0|${seed}`);
      expect(asked()).toEqual([...six, 's0|0', 's1|0', 's2|0']);

      report([
        { target: watched[0], isIntersecting: false },
        { target: watched[12], isIntersecting: true },
      ]);
      await settle();
      // The six stand: they are not announced again.
      expect(status()).toHaveTextContent('Six logos of Morra are drawn.');
      await answerAll();
      expect(asked().slice(9)).toEqual(['s12|0']);
      expect(within(row()).getByRole('img', { name: 'Morra in Style12' })).toBeInTheDocument();
    });
  });

  it('takes an unknown style as the first one', async () => {
    await show({ name: 'Morra', style: 'nope' });
    expect(whats('Morra')[0]).toBe('Morra|groove|0|0.5');
  });

  it('names a letter the style lacks and says what to do', async () => {
    const { engine } = await show({ name: 'MoЯЯa' });

    expect(screen.getByRole('alert')).toHaveTextContent(
      'Groove has no letter for “Я”. Change or leave out that letter.',
    );
    expect(nameField()).toHaveAttribute('aria-invalid', 'true');
    expect(screen.queryByRole('img')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Six more' })).not.toBeInTheDocument();
    // One answer says it for all six.
    expect(engine.requests).toHaveLength(1);

    await type('Morra');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(six('Morra')).toHaveLength(6);
  });

  it('names what is refused in a name, and offers nothing of it', async () => {
    const engine = fakeEngine({ styles: [GROOVE, { id: 'sharp', name: 'Sharp' }] });
    await show({ name: 'The Refused Band' }, engine);

    expect(screen.getByRole('alert')).toHaveTextContent("“Refused” can't be used in a logo.");
    expect(nameField()).toHaveAttribute('aria-invalid', 'true');
    // No picture anywhere, not of a style either, and nothing to take.
    expect(screen.queryByRole('img')).not.toBeInTheDocument();
    expect(within(row()).getAllByText("Can't draw this name")).toHaveLength(2);
    expect(screen.queryByRole('button', { name: 'Six more' })).not.toBeInTheDocument();
    expect(engine.taken).toEqual([]);

    await type('Morra');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(six('Morra')).toHaveLength(6);
  });

  it('asks for another style where a number is refused in this one', async () => {
    const engine = fakeEngine({ styles: [GROOVE, { id: 'sharp', name: 'Sharp' }] });
    await show({ name: 'Class of 88', style: 'sharp' }, engine);

    expect(screen.getByRole('alert')).toHaveTextContent(
      "“88” can't be used in the style Sharp. Choose another style.",
    );
    expect(within(row()).getByText('Not with “88”')).toBeInTheDocument();
    expect(engine.taken).toEqual([]);

    // The other style has its picture already, and draws the name.
    await fireEvent.click(radio('Groove'));
    await settle();
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(six('Class of 88')).toHaveLength(6);
  });

  it('refuses no name and a name that is too long', async () => {
    const { engine, navigate } = await show();
    await type('   ');
    expect(screen.getByRole('alert')).toHaveTextContent('Type a name first.');
    expect(engine.requests).toHaveLength(0);
    expect(navigate).not.toHaveBeenCalled();

    // A link can carry more than the field takes.
    await show({ name: 'a'.repeat(101) });
    expect(screen.getAllByRole('alert')[1]).toHaveTextContent('Use up to 100 characters.');
  });

  it('says that it cannot draw and tries again with a new engine', async () => {
    const broken = fakeEngine({ broken: true });
    const working = fakeEngine();
    const createEngine = vi
      .fn()
      .mockReturnValueOnce(broken.create())
      .mockReturnValue(working.create());
    await show({ name: 'Morra', createEngine });

    expect(screen.getByTestId('engine-failed')).toHaveTextContent("Can't draw logos");
    expect(broken.closed).toBe(true);
    expect(screen.queryByRole('button', { name: 'Six more' })).not.toBeInTheDocument();

    await fireEvent.click(button('Try again'));
    await settle();
    expect(screen.queryByTestId('engine-failed')).not.toBeInTheDocument();
    expect(six('Morra')).toHaveLength(6);
  });

  it('drops the answer to an older name', async () => {
    const engine = fakeEngine({ held: true });
    await show({ name: 'Morra' }, engine);
    expect(status()).toHaveTextContent('Drawing…');

    await type('Gesishel');
    // Still the one question about the older name.
    expect(engine.requests).toHaveLength(1);
    engine.answer();
    await settle();

    expect(screen.queryByRole('img')).not.toBeInTheDocument();
    expect(engine.requests[1]).toMatchObject({ name: 'Gesishel', seed: 0 });
    engine.answer();
    await settle();
    expect(six('Gesishel').length).toBe(1);
  });

  it('asks one thing at a time while the slider is dragged', async () => {
    const engine = fakeEngine({ held: true });
    const { navigate } = await show({ name: 'Morra' }, engine);
    // The six logos and the files of the chosen one.
    for (let i = 0; i < 7; i++) {
      engine.answer();
      await settle();
    }

    for (const value of [55, 70, 85, 100]) {
      await fireEvent.input(slider(), { target: { value } });
    }
    // One question, not four; the old pictures stay, dimmed.
    expect(engine.pending).toBe(1);
    expect(engine.requests).toHaveLength(7);
    expect(six('Morra')[1]).toHaveClass('stale');
    expect(navigate).not.toHaveBeenCalled();

    await fireEvent.change(slider());
    expect(navigate).toHaveBeenCalledExactlyOnceWith(
      '/logo?name=Morra&style=groove&seed=0&slider=100',
      { push: false },
    );
    while (engine.pending) {
      engine.answer();
      await settle();
    }
    // The answer for the first step was dropped; the six are drawn at the last one.
    expect(whats('Morra')).toEqual([0, 1, 2, 3, 4, 5].map((s) => `Morra|groove|${s}|1`));
    expect(engine.requests).toHaveLength(13);
  });

  it('works by keyboard: a form, a range and buttons', async () => {
    await show({ name: 'Morra' });
    // Enter in the field submits the form of its "Draw" button.
    expect(nameField().closest('form')).toContainElement(button('Draw'));
    expect(button('Draw')).toHaveAttribute('type', 'submit');
    expect(slider()).toHaveAttribute('type', 'range');
    for (const control of [button('Six more'), button('Morra, Groove, logo 2 of 6')]) {
      control.focus();
      expect(control).toHaveFocus();
    }
  });

  describe('taking the logo', () => {
    const files = () => screen.getByTestId('downloads');
    const svg = () => within(files()).getByRole('button', { name: 'Logo as SVG' });
    /** The files are pictures of the preview: `name|style|seed|slider`. */
    const previewed = () => picture(within(files()).getAllByRole('img')[0]).what;

    it('asks for the files of the chosen logo only, after the six', async () => {
      const engine = fakeEngine({ held: true });
      await show({ name: 'Morra', seed: 2 }, engine);
      for (let i = 0; i < 6; i++) {
        expect(engine.taken).toEqual([]);
        engine.answer();
        await settle();
      }
      expect(engine.taken).toEqual([{ name: 'Morra', style: 'groove', seed: 2, slider: 0.5 }]);
      // The six are there: nothing waits for the files.
      expect(status()).toHaveTextContent('Six logos of Morra are drawn.');
      expect(screen.queryByTestId('downloads')).not.toBeInTheDocument();
      engine.answer();
      await settle();
      expect(previewed()).toBe('Morra|groove|2|0.5');
    });

    it('follows the chosen logo, and gives nothing of the one before', async () => {
      const engine = fakeEngine({ held: true });
      await show({ name: 'Morra' }, engine);
      while (engine.pending) {
        engine.answer();
        await settle();
      }
      expect(svg()).toHaveAttribute('aria-disabled', 'false');

      await fireEvent.click(button('Morra, Groove, logo 4 of 6'));
      await settle();
      expect(svg()).toHaveAttribute('aria-disabled', 'true');
      engine.answer();
      await settle();
      expect(svg()).toHaveAttribute('aria-disabled', 'false');
      expect(previewed()).toBe('Morra|groove|3|0.5');
    });

    it('saves the file of the engine under the name of the band', async () => {
      const blobs: Blob[] = [];
      URL.createObjectURL = (blob) => `blob:${blobs.push(blob as Blob)}`;
      const names: string[] = [];
      const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (
        this: HTMLAnchorElement,
      ) {
        names.push(this.download);
      });
      await show({ name: 'AC/DC', seed: 1 });
      expect(names).toEqual([]);
      await fireEvent.click(svg());
      expect(names).toEqual(['AC-DC - Groove - black.svg']);
      expect(await blobs[0].text()).toBe('<svg fill="black">AC/DC|groove|1|0.5</svg>');
      click.mockRestore();
    });

    it('has no files of a name that cannot be drawn', async () => {
      const { engine } = await show({ name: 'MoЯ' });
      expect(engine.taken).toEqual([]);
      expect(screen.queryByTestId('downloads')).not.toBeInTheDocument();
    });
  });

  it('closes the engine when the page is left', async () => {
    const { engine, unmount } = await show({ name: 'Morra' });
    unmount();
    expect(engine.closed).toBe(true);
  });
});
