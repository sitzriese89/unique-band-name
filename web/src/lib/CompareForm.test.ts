import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';
import CompareForm from './CompareForm.svelte';
import { compareNames, comparePath } from './paths';

async function submit(values: string[]) {
  const navigate = vi.fn();
  render(CompareForm, { navigate });
  for (const [i, value] of values.entries()) {
    await fireEvent.input(screen.getByLabelText(`Band name ${i + 1}`), { target: { value } });
  }
  await fireEvent.click(screen.getByRole('button', { name: 'Compare' }));
  return navigate;
}

describe('CompareForm', () => {
  it('has five name fields', () => {
    render(CompareForm, { navigate: vi.fn() });
    expect(screen.getAllByRole('textbox')).toHaveLength(5);
  });

  it('goes to the compare URL of the trimmed, encoded names, skipping blank fields', async () => {
    const navigate = await submit([' Black Bird ', '', 'AC/DC', '  ', 'Weezer']);
    expect(navigate).toHaveBeenCalledExactlyOnceWith('/compare?names=Black%20Bird,AC%2FDC,Weezer');
  });

  it('refuses no names at all with a message', async () => {
    const navigate = await submit(['  ']);
    expect(navigate).not.toHaveBeenCalled();
    expect(screen.getByRole('alert')).toHaveTextContent('Type at least one band name.');
    expect(screen.getByLabelText('Band name 1')).toHaveAttribute('aria-invalid', 'true');
  });

  it('refuses a name with a comma, marking its field', async () => {
    const navigate = await submit(['Weezer', 'Crosby, Stills']);
    expect(navigate).not.toHaveBeenCalled();
    const field = screen.getByLabelText('Band name 2');
    expect(field).toHaveAttribute('aria-invalid', 'true');
    expect(field).toHaveAccessibleDescription("Band names can't contain commas.");
    expect(screen.getByLabelText('Band name 1')).not.toHaveAttribute('aria-invalid');
  });
});

describe('compare URLs', () => {
  it('reads back the names a compare URL was made from', () => {
    const names = ['Black Bird', '100% Fun & Games?', 'AC/DC'];
    const query = comparePath(names).split('?names=')[1];
    expect(compareNames(decodeURIComponent(query))).toEqual(names);
  });

  it('reads the names parameter as the server does', () => {
    expect(compareNames(' Weezer ,, ,Blackbird,')).toEqual(['Weezer', 'Blackbird']);
    expect(compareNames('')).toEqual([]);
    expect(compareNames(null)).toEqual([]);
  });
});
