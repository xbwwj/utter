globalThis.utter = (() => {
    const commands = Object.create(null);

    function configure(obj) {
        if (obj === null || typeof obj !== 'object' || Array.isArray(obj)) {
            throw new TypeError('utter.configure expects an object');
        }
        __utter_configure(JSON.stringify(obj));
    }

    function command(name, fn, opts) {
        if (typeof name !== 'string' || name.length === 0) {
            throw new TypeError('utter.command expects a non-empty string name');
        }
        if (name === 'js') {
            throw new TypeError("'js' is a reserved command name");
        }
        if (typeof fn !== 'function') {
            throw new TypeError('utter.command expects a function');
        }
        let doc = '';
        if (typeof opts === 'string') {
            doc = opts;
        } else if (opts && typeof opts.doc === 'string') {
            doc = opts.doc;
        }
        commands[name] = { fn, doc };
    }

    const editor = {
        setStatus(msg) {
            __utter_set_status(String(msg));
        },
        setError(msg) {
            __utter_set_error(String(msg));
        },
        currentPath() {
            return __utter_current_path() ?? null;
        },
        text() {
            return __utter_text();
        },
        selection() {
            return __utter_selection();
        },
    };

    return {
        configure,
        command,
        editor,
        // Internal helpers used by the Rust host.
        __hasCommand(name) {
            return name === 'js' || Object.prototype.hasOwnProperty.call(commands, name);
        },
        __commandListJson() {
            return JSON.stringify(
                Object.keys(commands).map((name) => [name, commands[name].doc]),
            );
        },
        __commandDoc(name) {
            return commands[name] ? commands[name].doc : null;
        },
        __callCommand(name, args) {
            if (!Object.prototype.hasOwnProperty.call(commands, name)) {
                throw new Error("no such command: '" + name + "'");
            }
            return commands[name].fn(String(args));
        },
    };
})();

// Basic console implementation routed to the Rust logger/status line.
globalThis.console = (() => {
    function emit(level, values) {
        const msg = values
            .map((v) => {
                if (typeof v === 'string') return v;
                try {
                    const json = JSON.stringify(v);
                    if (json !== undefined) return json;
                } catch (_) {}
                return String(v);
            })
            .join(' ');
        __utter_console(level, msg);
    }
    return {
        log: (...args) => emit('log', args),
        info: (...args) => emit('info', args),
        warn: (...args) => emit('warn', args),
        error: (...args) => emit('error', args),
    };
})();
