import { fireEvent, render, screen, within } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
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

async function type(name: string) {
  await fireEvent.input(nameField(), { target: { value: name } });
  await fireEvent.click(button('Draw'));
  await settle();
}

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
    expect(screen.getByRole('status')).toHaveTextContent('Six logos of Morra are drawn.');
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
    expect(screen.getByRole('status')).toHaveTextContent('Drawing…');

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
    for (let i = 0; i < 6; i++) {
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

  it('closes the engine when the page is left', async () => {
    const { engine, unmount } = await show({ name: 'Morra' });
    unmount();
    expect(engine.closed).toBe(true);
  });
});
