;; case evaluated while a macro expands (#1220): the macro body and a helper
;; it calls both dispatch on unevaluated constants.
(defn char-kind [c]
  (case c
    (\0 \1 \2) :digit
    \a :lower
    :other))

(defmacro kinds [& cs]
  (mapv char-kind cs))

(defmacro sym-kind [s]
  (case s
    foo :foo
    (bar baz) :bar-or-baz
    "str" :string
    nil :nil
    :none))

(defmacro no-match [x]
  (try
    (case x 1 :one)
    (catch Exception e (ex-message e))))

(prn (kinds \0 \a \z))
(prn (sym-kind foo) (sym-kind baz) (sym-kind "str") (sym-kind nil) (sym-kind qux))
(prn (no-match 2))
