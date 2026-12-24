// What the last pressed "Save" has to say (`SaveNote`): one note on the page at a time.

export const lastSave = $state<{ by: string; name: string; full: boolean }>({
  by: '',
  name: '',
  full: false,
});
