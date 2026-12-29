globalThis.utter = (() => {
    const commands = Object.create(null);

    function ensureConfigurable() {
        if (__utterIsEditorActive()) {
            throw new Error(
                'utter.options and utter.keymaps can only be modified during startup configuration',
            );
        }
    }

    function stringifyValue(value, what) {
        if (value === undefined) {
            throw new TypeError(`${what} cannot be undefined`);
        }
        let json;
        try {
            json = JSON.stringify(value);
        } catch (err) {
            throw new TypeError(`${what} must be JSON-serializable: ${err.message}`);
        }
        if (json === undefined) {
            throw new TypeError(`${what} must be JSON-serializable`);
        }
        return json;
    }

    function wrapOptions(path) {
        return new Proxy(
            {},
            {
                get(_target, prop) {
                    if (typeof prop !== 'string' || prop === 'then') {
                        return undefined;
                    }
                    const json = __utterGetOption(
                        JSON.stringify(path.concat(prop)),
                    );
                    if (typeof json !== 'string') {
                        return undefined;
                    }
                    const value = JSON.parse(json);
                    if (
                        value !== null &&
                        typeof value === 'object' &&
                        !Array.isArray(value)
                    ) {
                        return wrapOptions(path.concat(prop));
                    }
                    return value;
                },
                set(_target, prop, value) {
                    if (typeof prop !== 'string') {
                        return false;
                    }
                    ensureConfigurable();
                    __utterSetOption(
                        JSON.stringify(path.concat(prop)),
                        stringifyValue(value, `utter.options.${path.concat(prop).join('.')}`),
                    );
                    return true;
                },
            },
        );
    }

    const options = wrapOptions([]);

    const keymaps = {
        set(mode, lhs, rhs, opts) {
            if (typeof mode !== 'string' || mode.length === 0) {
                throw new TypeError('utter.keymaps.set expects a mode string');
            }
            if (typeof lhs !== 'string' || lhs.length === 0) {
                throw new TypeError('utter.keymaps.set expects a key string');
            }
            if (typeof rhs !== 'string' || rhs.length === 0) {
                throw new TypeError('utter.keymaps.set expects a command string');
            }
            let description = null;
            if (opts !== undefined) {
                if (opts === null || typeof opts !== 'object' || Array.isArray(opts)) {
                    throw new TypeError('utter.keymaps.set options must be an object');
                }
                if (opts.description !== undefined) {
                    if (typeof opts.description !== 'string') {
                        throw new TypeError('keymap description must be a string');
                    }
                    description = opts.description;
                }
            }
            ensureConfigurable();
            __utterSetKeymap(mode, lhs, rhs, description);
        },
    };

    const commandsApi = {
        register(name, handler, opts) {
            if (typeof name !== 'string' || name.length === 0) {
                throw new TypeError(
                    'utter.commands.register expects a non-empty string name',
                );
            }
            if (name === 'js') {
                throw new TypeError("'js' is a reserved command name");
            }
            if (typeof handler !== 'function') {
                throw new TypeError('utter.commands.register expects a function');
            }
            let description = '';
            if (opts !== undefined) {
                if (opts === null || typeof opts !== 'object' || Array.isArray(opts)) {
                    throw new TypeError(
                        'utter.commands.register options must be an object',
                    );
                }
                if (opts.description !== undefined) {
                    if (typeof opts.description !== 'string') {
                        throw new TypeError('command description must be a string');
                    }
                    description = opts.description;
                }
            }
            commands[name] = { handler, description };
        },
    };

    const themes = {
        define(name, definition) {
            if (typeof name !== 'string' || name.length === 0) {
                throw new TypeError(
                    'utter.themes.define expects a non-empty string name',
                );
            }
            if (
                definition === null ||
                typeof definition !== 'object' ||
                Array.isArray(definition)
            ) {
                throw new TypeError(
                    'utter.themes.define expects a theme definition object',
                );
            }
            __utterDefineTheme(
                name,
                stringifyValue(definition, `utter.themes.define(${name})`),
            );
        },
    };

    const languages = {
        define(id, definition) {
            if (typeof id !== 'string' || id.length === 0) {
                throw new TypeError(
                    'utter.languages.define expects a non-empty string id',
                );
            }
            if (
                definition === null ||
                typeof definition !== 'object' ||
                Array.isArray(definition)
            ) {
                throw new TypeError(
                    'utter.languages.define expects a language definition object',
                );
            }
            ensureConfigurable();
            __utterDefineLanguage(
                id,
                stringifyValue(definition, `utter.languages.define(${id})`),
            );
        },
    };

    const languageServers = {
        define(name, definition) {
            if (typeof name !== 'string' || name.length === 0) {
                throw new TypeError(
                    'utter.languageServers.define expects a non-empty string name',
                );
            }
            if (
                definition === null ||
                typeof definition !== 'object' ||
                Array.isArray(definition)
            ) {
                throw new TypeError(
                    'utter.languageServers.define expects a server definition object',
                );
            }
            ensureConfigurable();
            __utterDefineLanguageServer(
                name,
                stringifyValue(
                    definition,
                    `utter.languageServers.define(${name})`,
                ),
            );
        },
    };

    const grammars = {
        define(name, definition) {
            if (typeof name !== 'string' || name.length === 0) {
                throw new TypeError(
                    'utter.grammars.define expects a non-empty string name',
                );
            }
            if (
                definition === null ||
                typeof definition !== 'object' ||
                Array.isArray(definition)
            ) {
                throw new TypeError(
                    'utter.grammars.define expects a grammar definition object',
                );
            }
            ensureConfigurable();
            __utterDefineGrammar(
                name,
                stringifyValue(definition, `utter.grammars.define(${name})`),
            );
        },
    };

    const renderListeners = [];

    // Called by the Rust render loop before each frame.
    globalThis.__utterDispatchRender = function (ctxJson) {
        const ctx = JSON.parse(ctxJson);
        for (const handler of renderListeners.slice()) {
            try {
                handler(ctx);
            } catch (err) {
                console.error(
                    'render hook failed:',
                    err && err.stack ? err.stack : String(err),
                );
            }
        }
    };

    const events = {
        on(name, handler) {
            if (name !== 'render') {
                throw new Error(
                    `utter.events.on: unsupported event '${String(name)}' (expected 'render')`,
                );
            }
            if (typeof handler !== 'function') {
                throw new TypeError('utter.events.on expects a function handler');
            }
            renderListeners.push(handler);
            return () => {
                const index = renderListeners.indexOf(handler);
                if (index >= 0) renderListeners.splice(index, 1);
            };
        },
    };

    const decorations = {
        set(name, marks) {
            if (typeof name !== 'string' || name.length === 0) {
                throw new TypeError(
                    'utter.decorations.set expects a non-empty string layer name',
                );
            }
            if (!Array.isArray(marks)) {
                throw new TypeError('utter.decorations.set expects an array of marks');
            }
            __utterSetDecorations(
                name,
                stringifyValue(marks, `utter.decorations.set(${name})`),
            );
        },
        clear(name) {
            if (typeof name !== 'string' || name.length === 0) {
                throw new TypeError(
                    'utter.decorations.clear expects a non-empty string layer name',
                );
            }
            __utterSetDecorations(name, '[]');
        },
    };

    const text = {
        width(value) {
            return __utterTextWidth(String(value));
        },
    };

    const treesitter = {
        query(language, source) {
            if (typeof language !== 'string' || language.length === 0) {
                throw new TypeError(
                    'utter.treesitter.query expects a non-empty language name',
                );
            }
            const id = __utterQueryNew(language, String(source));
            return {
                captures() {
                    return JSON.parse(__utterQueryCaptures(id));
                },
            };
        },
    };

    const editor = {
        setStatus(msg) {
            __utterSetStatus(String(msg));
        },
        setError(msg) {
            __utterSetError(String(msg));
        },
        getCurrentPath() {
            return __utterGetCurrentPath() ?? null;
        },
        getText() {
            return __utterGetText();
        },
        getSelection() {
            return __utterGetSelection();
        },
    };

    return {
        options,
        keymaps,
        themes,
        languages,
        languageServers,
        grammars,
        commands: commandsApi,
        events,
        decorations,
        text,
        treesitter,
        editor,
        // Internal helpers used by the Rust host.
        __utterHasCommand(name) {
            return name === 'js' || Object.prototype.hasOwnProperty.call(commands, name);
        },
        __utterCommandListJson() {
            return JSON.stringify(
                Object.keys(commands).map((name) => [
                    name,
                    commands[name].description,
                ]),
            );
        },
        __utterCommandDescription(name) {
            return commands[name] ? commands[name].description : null;
        },
        __utterCallCommand(name, args) {
            if (!Object.prototype.hasOwnProperty.call(commands, name)) {
                throw new Error("no such command: '" + name + "'");
            }
            return commands[name].handler({ args: String(args) });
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
        __utterConsole(level, msg);
    }
    return {
        log: (...args) => emit('log', args),
        info: (...args) => emit('info', args),
        warn: (...args) => emit('warn', args),
        error: (...args) => emit('error', args),
    };
})();
