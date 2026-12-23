class State {
    #state;
    #stateId;
    #data;
    #is_inert;

    constructor(initialValue, data, is_inert) {
        this.#state = initialValue;
        this.#is_inert = is_inert;
        if (!is_inert) {
            this.#data = data;
            this.#stateId = crypto.randomUUID();
        }
    }

    snapshot() {
        return this.#state;
    }

    subscribe(callback) {
        if (this.#is_inert) {
            console.error(`Attempt to wrongfully subscribe to inert state: ${this.#state}`);
            alert(`Attempt to wrongfully subscribe to inert state: ${this.#state}`);
            return;
        }

        let f = (_) => {
            callback();
        };
        document.addEventListener(this.#stateId, f);
        
        return () => {
            document.removeEventListener(this.#stateId, f);
        }
    }

    mutate(newState) {
        if (this.#is_inert) {
            console.error(`Attempt to wrongfully subscribe to inert state: ${this.#state}`);
            alert(`Attempt to wrongfully subscribe to inert state: ${this.#state}`);
            return;
        }

        if (Object.hasOwn(this.#data, "validate") && !this.#data.validate(newState)) {
            return;
        }

        let oldState = this.#state;
        this.#state = newState;

        document.dispatchEvent(new CustomEvent(this.#stateId, {
            detail: {
                newState: this.#state,
                oldState: oldState
            }
        }));
    }
}

export function create(initialValue, data) {
    return new State(initialValue, data, false);
}

// Used to wrap regular stateless values in states, for use in homogeneous collections.
// An example of this is custom pieces' callback inputs, which internally must be stored
// as a state to be easily used in bind/callback/state functions alongside actual states,
// but they cannot be mutated nor subscribed to.
export function create_inert(value) {
    return new State(value, {}, true);
}

export function is_state(state) {
    return state instanceof State;
}
