(() => {
    const filters = {
        from: 'Sender or me',
        in: 'Conversation',
        has: 'Link or attachment',
        before: 'Through YYYY-MM-DD',
        after: 'From YYYY-MM-DD',
    };

    function setup(shell) {
        const input = shell.querySelector('input');
        const menu = shell.querySelector('.im-search-options');
        const tokens = () => Array.from(shell.querySelectorAll('.im-search-token'));
        let selected = -1;
        let completion;
        let timer;
        let request;

        menu.id = input.id + '-options';
        input.setAttribute('role', 'combobox');
        input.setAttribute('aria-autocomplete', 'list');
        input.setAttribute('aria-controls', menu.id);

        function close() {
            clearTimeout(timer);
            request?.abort();
            menu.hidden = true;
            menu.replaceChildren();
            selected = -1;
            completion = null;
            input.setAttribute('aria-expanded', 'false');
            input.removeAttribute('aria-activedescendant');
        }

        function select(index) {
            selected = index;
            Array.from(menu.children).forEach((row, i) => row.setAttribute('aria-selected', i === index));
            const row = menu.children[index];
            input.setAttribute('aria-activedescendant', row.id);
            row.scrollIntoView({ block: 'nearest' });
        }

        function update(text) {
            input.value = text;
            input.focus();
            input.dispatchEvent(new Event('input', { bubbles: true }));
        }

        function addFilter(key, value, prefix) {
            const exact = key === 'in' || (key === 'from' && value !== 'me');
            const token = key + ':' + (exact ? '"' + value.replaceAll('"', '""') + '"' : value);
            for (const chip of tokens()) {
                if (chip.dataset.token === token || (key !== 'has' && chip.dataset.token.startsWith(key + ':'))) {
                    chip.remove();
                }
            }

            const chip = document.createElement('button');
            chip.type = 'button';
            chip.className = 'im-search-token';
            chip.dataset.token = token;
            chip.title = 'Remove ' + token;
            chip.setAttribute('aria-label', chip.title);
            const label = document.createElement('span');
            label.textContent = value;
            chip.append(key + ':', label, '×');
            input.before(chip);
            update(prefix ? prefix + ' ' : '');
        }

        function option(key, label, choose) {
            const row = document.createElement('div');
            const operator = document.createElement('b');
            const value = document.createElement('span');
            const index = menu.children.length;
            row.id = menu.id + '-' + index;
            row.setAttribute('role', 'option');
            row.setAttribute('aria-selected', 'false');
            operator.textContent = key + ':';
            value.textContent = label;
            row.append(operator, value);
            row.addEventListener('mousemove', () => {
                if (selected !== index) select(index);
            });
            row.addEventListener('click', choose);
            menu.append(row);
            menu.hidden = false;
            input.setAttribute('aria-expanded', 'true');
        }

        function suggest(showFilters) {
            close();
            const text = input.value;
            if (document.activeElement !== input || input.selectionStart !== text.length) return;
            const match = text.match(/(?:^|\s)(from|in|has):(?:"([^"]*)|([^\s"]*))$/i);
            if (match) {
                const key = match[1].toLowerCase();
                const q = match[2] ?? match[3];
                const prefix = text.slice(0, match.index);
                request = new AbortController();
                const { signal } = request;
                timer = setTimeout(async () => {
                    try {
                        const params = new URLSearchParams({ filter: key, q });
                        const response = await fetch('/api/search/suggestions?' + params, { signal });
                        if (!response.ok) return;
                        const values = await response.json();
                        if (signal.aborted) return;
                        const exact = values.find(value => value.toLowerCase() === q.toLowerCase());
                        if (!showFilters && exact) {
                            completion = () => addFilter(key, exact, prefix);
                            return;
                        }
                        for (const value of values) {
                            option(key, value, () => addFilter(key, value, prefix));
                        }
                    } catch (error) {
                        if (!signal.aborted) console.warn('Could not load search suggestions', error);
                    }
                }, 100);
                return;
            }

            const word = text.match(/\S*$/)[0];
            if (!word && !showFilters) return;
            const prefix = text.slice(0, text.length - word.length);
            for (const [key, hint] of Object.entries(filters)) {
                if (key.startsWith(word.toLowerCase())) {
                    option(key, hint, () => update(prefix + key + ':'));
                }
            }
        }

        input.addEventListener('htmx:configRequest', event => {
            if (/(?:^|\s)(from|in|has|before|after):$/i.test(input.value)) {
                event.preventDefault();
                return;
            }
            const query = tokens().map(chip => chip.dataset.token);
            query.push(input.value);
            event.detail.parameters.q = query.join(' ').trim();
        });
        input.addEventListener('input', () => suggest(false));
        input.addEventListener('focus', () => suggest(true));
        input.addEventListener('click', () => suggest(true));
        input.addEventListener('blur', close);
        menu.addEventListener('mousedown', event => event.preventDefault());

        shell.addEventListener('click', event => {
            const chip = event.target.closest('.im-search-token');
            if (chip) {
                chip.remove();
                update(input.value);
            } else if (event.target.closest('.im-search-clear')) {
                tokens().forEach(token => token.remove());
                update('');
            }
        });

        input.addEventListener('keydown', event => {
            if (event.isComposing) return;
            if (completion && (event.key === 'Enter' || (event.key === 'Tab' && !event.shiftKey))) {
                event.preventDefault();
                completion();
                return;
            }
            if (event.key === 'Backspace' && !input.value && tokens().length) {
                event.preventDefault();
                tokens().at(-1).click();
                return;
            }
            if (menu.hidden) {
                if (event.key === 'Enter') close();
                return;
            }
            const count = menu.children.length;
            if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
                event.preventDefault();
                const next = event.key === 'ArrowDown' ? selected + 1 : Math.max(0, selected) - 1;
                select((next + count) % count);
            } else if (event.key === 'Enter' || (event.key === 'Tab' && !event.shiftKey)) {
                if (selected >= 0 || (event.key === 'Tab' && input.value)) {
                    event.preventDefault();
                    menu.children[Math.max(0, selected)].click();
                } else {
                    close();
                }
            } else if (event.key === 'Escape') {
                event.preventDefault();
                close();
            }
        });
        close();
    }

    function init() {
        document.querySelectorAll('.im-search-shell').forEach(setup);
    }

    init();
    document.addEventListener('htmx:historyRestore', init);
})();
