import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import NameForm from './NameForm.svelte';

async function submitName(name: string) {
  const navigate = vi.fn();
  render(NameForm, { navigate });
  const input = screen.getByLabelText('Band name');
  await fireEvent.input(input, { target: { value: name } });
  await fireEvent.click(screen.getByRole('button', { name: 'Check' }));
  return { navigate, input };
}

describe('NameForm', () => {
  it('goes to the result page of the trimmed, URL-encoded name', async () => {
    const { navigate } = await submitName('  Black Bird ');
    expect(navigate).toHaveBeenCalledExactlyOnceWith('/check/Black%20Bird');
  });

  it('encodes characters that would break the path', async () => {
    const { navigate } = await submitName('AC/DC & Friends?');
    expect(navigate).toHaveBeenCalledExactlyOnceWith('/check/AC%2FDC%20%26%20Friends%3F');
  });

  it.each(['', '   '])('refuses an empty name (%j) with a message', async (name) => {
    const { navigate, input } = await submitName(name);
    expect(navigate).not.toHaveBeenCalled();
    expect(screen.getByRole('alert')).toHaveTextContent('Type a band name first.');
    expect(input).toHaveAttribute('aria-invalid', 'true');
    expect(input).toHaveAccessibleDescription('Type a band name first.');
  });

  it('clears the message once the name is typed', async () => {
    const { input } = await submitName('');
    await fireEvent.input(input, { target: { value: 'Blackbird' } });
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });
});
