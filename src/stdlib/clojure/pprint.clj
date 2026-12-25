;; Compiler-owned native `clojure.pprint` namespace (issues #243, #1315).
;;
;; Embedded like `clojure.string`: `(:require [clojure.pprint ...])` and qualified
;; `clojure.pprint/...` references resolve offline to this file. It provides
;; `pprint`, the `simple-dispatch` multimethod (#1349), `write`, `write-out`,
;; `*print-pprint-dispatch*`,
;; `with-pprint-dispatch` and `formatter-out`, on top of the native `pr` and the
;; `*out*` rebinding of `binding` and `with-out-str`.
;;
;; Layout (#1315) ports the subset of Clojure 1.12.5's pretty_writer.clj that
;; `formatter-out` directives need: logical blocks with a prefix and suffix,
;; linear, fill, miser and mandatory conditional newlines, the
;; `*print-right-margin*` of 72 and the `*print-miser-width*` of 40, and the
;; dropping of trailing whitespace before a newline. A session state atom
;; buffers the tokens as the JVM's pretty writer does; text that dispatch
;; functions print goes to a string writer bound to `*out*` for each `~w`
;; and enters the session when the next token or the dispatch's end arrives.
;;
;; Differences from Clojure/JVM 1.12.5, all explicit:
;; - `simple-dispatch`'s `:default` method prints with the single-line `pr`,
;;   which every value without its own method uses: collections are not
;;   laid out across lines, and nested elements are not dispatched again;
;; - `formatter-out` accepts only the directives `~w`, `~_` (with `:` and
;;   `@`), `~^`, `~%`, `~~`, `~{…~}` (with `@`) and the logical block
;;   `~<…~;…~;…~:>` (with `@`), without parameters; others throw `ex-info`
;;   with `{:kind :unsupported}`;
;; - `:length`, `:level` and the other `write` options are accepted and ignored;
;;   there are no per-line prefixes and no `pprint-indent`.
;; Errors come from the dispatch function or the writer and propagate unchanged.
(ns clojure.pprint
  (:require [clojure.string :as str]))

(defmulti simple-dispatch
  "Prints `object` to `*out*` and returns nil, dispatched on `(class object)`
  as on the JVM, so a program's `defmethod` prints its own types (#1349).

  Accepts any value. The `:default` method prints with `pr` on one line:
  unlike the JVM, collections are not laid out across lines and their
  elements are not dispatched again."
  class)

(defmethod simple-dispatch :default [object]
  (pr object))

(def ^:dynamic *print-pprint-dispatch*
  "The function `pprint`, `write` and the `~w` directive call to print a value
  (#1315); `simple-dispatch` by default."
  simple-dispatch)

(def ^:dynamic *print-right-margin*
  "The column the pretty printer keeps output before, 72 as on the JVM."
  72)

(def ^:dynamic *print-miser-width*
  "The width, before the right margin, where a logical block starting there
  breaks its fill newlines as linear ones, 40 as on the JVM."
  40)

(defmacro with-pprint-dispatch
  "Runs `body` with `*print-pprint-dispatch*` bound to `function`, returning
  the value of its last form."
  [function & body]
  `(binding [*print-pprint-dispatch* ~function] ~@body))

;; -- Pretty-writer session (port of pretty_writer.clj) -------------------------
;; The state atom holds :out (written strings), :col, :mode (:writing until the
;; first conditional newline, then :buffering), :buffer (tokens), :pos (the
;; position of the next token in the buffered text), :tws (pending trailing
;; whitespace) and :lb, the current logical block: an atom of :parent,
;; :prefix, :suffix, :start-col, :indent, :done-nl and :intra-nl.

(def ^:dynamic ^:private *session*
  "The state atom of the pretty-writer session being written, or nil."
  nil)

(def ^:dynamic ^:private *mark*
  "The volatile count of the characters of `*out*` the session has taken."
  nil)

(defn- new-block
  "A logical block atom inside `parent` with `prefix` and `suffix`."
  [parent prefix suffix]
  (atom {:parent parent :prefix prefix :suffix suffix :start-col 0 :indent 0
         :done-nl false :intra-nl false}))

(defn- new-session
  "The state atom of a session that starts at column 0."
  []
  (atom {:out [] :col 0 :mode :writing :buffer [] :pos 0 :tws nil
         :lb (new-block nil nil nil)}))

(defn- column-after
  "The column after writing `s` from column `col`."
  [col s]
  (if-let [i (str/last-index-of s "\n")]
    (- (count s) i 1)
    (+ col (count s))))

(defn- base-write!
  "Writes `s` to the session's output, tracking the column."
  [st s]
  (when (seq s)
    (swap! st (fn [m] (assoc m :out (conj (:out m) s) :col (column-after (:col m) s))))))

(defn- write-white-space!
  "Writes and clears the pending trailing whitespace."
  [st]
  (when-let [tws (:tws @st)]
    (base-write! st tws)
    (swap! st assoc :tws nil)))

(defn- ancestor?
  "Whether logical block `parent` strictly encloses block `child`."
  [parent child]
  (loop [b (:parent @child)]
    (cond (nil? b) false
          (identical? parent b) true
          :else (recur (:parent @b)))))

(defn- buffer-length
  "The text length that `tokens` span."
  [tokens]
  (if (seq tokens) (- (:end (last tokens)) (:start (first tokens))) 0))

(defn- tokens-fit?
  "Whether `tokens` fit before the right margin from the current column."
  [st tokens]
  (< (+ (:col @st) (buffer-length tokens)) *print-right-margin*))

(defn- linear-nl?
  "Whether a linear newline of block `lb` breaks before `section`."
  [st lb section]
  (or (:done-nl @lb) (not (tokens-fit? st section))))

(defn- miser-nl?
  "Whether a newline of block `lb` breaks in miser style before `section`."
  [st lb section]
  (and (>= (:start-col @lb) (- *print-right-margin* *print-miser-width*))
       (linear-nl? st lb section)))

(defn- emit-nl?
  "Whether newline token `newl` breaks, given the `section` and `subsection`
  after it."
  [st newl section subsection]
  (let [lb (:lb newl)]
    (case (:kind newl)
      :linear (linear-nl? st lb section)
      :miser (miser-nl? st lb section)
      :fill (or (:intra-nl @lb) (not (tokens-fit? st subsection))
                (miser-nl? st lb section))
      :mandatory true)))

(defn- update-nl-state!
  "Records a newline in block `lb` and in each block enclosing it."
  [lb]
  (swap! lb merge {:intra-nl false :done-nl true})
  (loop [b (:parent @lb)]
    (when b
      (swap! b merge {:done-nl true :intra-nl true})
      (recur (:parent @b)))))

(defn- emit-nl!
  "Writes a newline and the indentation of newline token `token`'s block."
  [st token]
  (let [lb (:lb token)]
    (base-write! st "\n")
    (swap! st assoc :tws nil)
    (base-write! st (apply str (repeat (:indent @lb) \space)))
    (update-nl-state! lb)))

(defn- write-token!
  "Writes buffered `token` to the output, as the JVM's write-token does."
  [st token]
  (let [lb (:lb token)]
    (case (:t token)
      :start (do (when-let [prefix (:prefix @lb)] (base-write! st prefix))
                 (let [col (:col @st)] (swap! lb merge {:start-col col :indent col})))
      :end (when-let [suffix (:suffix @lb)] (base-write! st suffix))
      :blob (base-write! st (:data token))
      :nl (do (if (or (= :mandatory (:kind token))
                      (and (not= :fill (:kind token)) (:done-nl @lb)))
                (emit-nl! st token)
                (when-let [tws (:tws @st)] (base-write! st tws)))
              (swap! st assoc :tws nil)))))

(defn- write-tokens!
  "Writes `tokens`, then the pending whitespace when `force?`."
  [st tokens force?]
  (doseq [token tokens]
    (when-not (= :nl (:t token))
      (when-let [tws (:tws @st)] (base-write! st tws)))
    (write-token! st token)
    (swap! st assoc :tws (:tws token)))
  (when force? (write-white-space! st)))

(defn- nl-token?
  "Whether `token` is a conditional newline."
  [token]
  (= :nl (:t token)))

(defn- get-section
  "The tokens after the newline that starts `buffer` up to a newline of an
  enclosing block, and the tokens after that."
  [buffer]
  (let [lb (:lb (first buffer))
        section (seq (take-while #(not (and (nl-token? %) (ancestor? (:lb %) lb)))
                                 (next buffer)))]
    [section (seq (drop (inc (count section)) buffer))]))

(defn- get-sub-section
  "The tokens after the newline that starts `buffer` up to a newline of its
  block or of an enclosing one."
  [buffer]
  (let [lb (:lb (first buffer))]
    (seq (take-while #(not (and (nl-token? %) (or (identical? (:lb %) lb) (ancestor? (:lb %) lb))))
                     (next buffer)))))

(declare write-token-string!)

(defn- write-long-section!
  "Writes the overflowing `section` and returns the tokens left with
  `remainder`, forcing a section without newlines out."
  [st section remainder]
  (let [rem2 (write-token-string! st section)]
    (if (= rem2 section)
      (do (write-tokens! st section false) remainder)
      (into [] (concat rem2 remainder)))))

(defn- write-token-string!
  "Writes the tokens of `tokens` up to its first newline, decides that newline,
  and returns the tokens left, as the JVM's write-token-string does."
  [st tokens]
  (let [pre (seq (take-while #(not (nl-token? %)) tokens))
        b (seq (drop (count pre) tokens))]
    (when pre (write-tokens! st pre false))
    (when b
      (let [[section remainder] (get-section b)
            result (if (emit-nl? st (first b) section (get-sub-section b))
                     (do (emit-nl! st (first b)) (next b))
                     b)]
        (if (tokens-fit? st result)
          result
          (write-long-section! st section remainder))))))

(defn- write-line!
  "Writes buffered tokens while the buffer does not fit on the line."
  [st]
  (loop [buffer (:buffer @st)]
    (swap! st assoc :buffer (into [] buffer))
    (when-not (tokens-fit? st buffer)
      (let [new-buffer (write-token-string! st buffer)]
        (when-not (identical? buffer new-buffer)
          (recur new-buffer))))))

(defn- add-to-buffer!
  "Buffers `token`, writing lines once the buffer overflows."
  [st token]
  (swap! st update :buffer conj token)
  (when-not (tokens-fit? st (:buffer @st))
    (write-line! st)))

(defn- write-buffered-output!
  "Writes every buffered token."
  [st]
  (write-line! st)
  (when-let [buffer (seq (:buffer @st))]
    (write-tokens! st buffer true)
    (swap! st assoc :buffer [])))

(defn- write-blob!
  "Writes text `s0` without newlines: directly while writing, else as a
  buffered blob whose trailing whitespace is kept apart."
  [st s0]
  (let [s (str/trimr s0)
        tws (subs s0 (count s))]
    (if (= :writing (:mode @st))
      (do (write-white-space! st) (base-write! st s) (swap! st assoc :tws tws))
      (let [start (:pos @st)
            end (+ start (count s0))]
        (swap! st assoc :pos end)
        (add-to-buffer! st {:t :blob :data s :tws tws :start start :end end})))))

(defn- lines-of
  "The lines of `s` split at each newline, keeping empty ones; no regex, so a
  program that pretty prints links no regex engine."
  [s]
  (loop [lines [] from 0]
    (if-let [i (str/index-of s "\n" from)]
      (recur (conj lines (subs s from i)) (inc i))
      (conj lines (subs s from)))))

(defn- write-lines!
  "Writes the lines of `s` before its last newline, which end any buffering,
  and returns its last line."
  [st s]
  (let [lines (lines-of s)]
    (if (= :writing (:mode @st))
      (do (write-white-space! st) (base-write! st (first lines)))
      (let [start (:pos @st)
            end (+ start (count (first lines)))]
        (swap! st assoc :pos end)
        (add-to-buffer! st {:t :blob :data (first lines) :tws nil :start start :end end})
        (write-buffered-output! st)))
    (base-write! st "\n")
    (doseq [line (butlast (rest lines))]
      (base-write! st (str line "\n")))
    (last lines)))

(defn- write-text!
  "Writes text `s` to session `st`, as the JVM's pretty writer writes a string."
  [st s]
  (write-blob! st (if (str/index-of s "\n") (write-lines! st s) s)))

(defn- flush-capture!
  "Moves the text printed to `*out*` since the last move into the session."
  []
  (when-let [mark *mark*]
    (let [text (str *out*)]
      (when (< @mark (count text))
        (let [fresh (subs text @mark)]
          (vreset! mark (count text))
          (write-text! *session* fresh))))))

(defn- start-block!
  "Starts a logical block with `prefix` and `suffix` in the session."
  [prefix suffix]
  (flush-capture!)
  (let [st *session*
        lb (new-block (:lb @st) prefix suffix)]
    (swap! st assoc :lb lb)
    (if (= :writing (:mode @st))
      (do (write-white-space! st)
          (when prefix (base-write! st prefix))
          (let [col (:col @st)] (swap! lb merge {:start-col col :indent col})))
      (let [start (:pos @st) end (+ start (count prefix))]
        (swap! st assoc :pos end)
        (add-to-buffer! st {:t :start :lb lb :start start :end end})))))

(defn- end-block!
  "Ends the current logical block of the session."
  []
  (flush-capture!)
  (let [st *session*
        lb (:lb @st)
        suffix (:suffix @lb)]
    (if (= :writing (:mode @st))
      (do (write-white-space! st) (when suffix (base-write! st suffix)))
      (let [start (:pos @st) end (+ start (count suffix))]
        (swap! st assoc :pos end)
        (add-to-buffer! st {:t :end :lb lb :start start :end end})))
    (swap! st assoc :lb (:parent @lb))))

(defn- newline!
  "Buffers a conditional newline of `kind` (:linear, :fill, :miser or
  :mandatory) in the current logical block."
  [kind]
  (flush-capture!)
  (let [st *session*
        pos (:pos @st)]
    (swap! st assoc :mode :buffering)
    (add-to-buffer! st {:t :nl :kind kind :lb (:lb @st) :start pos :end pos})))

(defn- captured
  "Calls `f` with `*out*` bound to a fresh string writer whose text enters the
  session."
  [f]
  (flush-capture!)
  (binding [*out* (java.io.StringWriter.) *mark* (volatile! 0)]
    (f)
    (flush-capture!)))

(defn write-out
  "Prints `object` with `*print-pprint-dispatch*` in the current
  pretty-writer session, as a dispatch method does for a nested value, and
  returns nil. Unlike the JVM, which throws ClassCastException when `*out*` is
  not a pretty writer, outside `pprint`, `write` and `formatter-out` it prints
  straight to `*out*`."
  [object]
  (if *session*
    (captured #(*print-pprint-dispatch* object))
    (*print-pprint-dispatch* object))
  nil)

(defn- with-pretty-writer
  "Calls `f` in a pretty-writer session over `*out*`, or in the current one;
  returns the column the output ends at."
  [f]
  (if *session*
    (do (f) (:col @*session*))
    (let [st (new-session)]
      (binding [*session* st] (f))
      (if (= :buffering (:mode @st))
        (write-tokens! st (:buffer @st) true)
        (write-white-space! st))
      (print (apply str (:out @st)))
      (:col @st))))

;; -- formatter-out ------------------------------------------------------------
;; A format string compiles to items: strings and directive maps {:d char
;; :colon bool :at bool}, where `~{` holds its :body and `~<` its :segments.

(defn- unsupported-directive
  "Throws the error of format directive `text` outside the supported subset."
  [text]
  (throw (ex-info (str "formatter-out: diretiva não suportada: " text)
                  {:kind :unsupported :directive text})))

(defn- scan-directive
  "The directive map of the `~` at index `i` of `fmt` and the index after it."
  [fmt i]
  (loop [j (inc i) colon false at false]
    (let [c (when (< j (count fmt)) (nth fmt j))]
      (case c
        \: (recur (inc j) true at)
        \@ (recur (inc j) colon true)
        nil (unsupported-directive (subs fmt i))
        (if (contains? #{\w \_ \^ \% \~ \{ \} \< \> \;} c)
          [{:d c :colon colon :at at} (inc j)]
          (unsupported-directive (subs fmt i (inc j))))))))

(defn- scan-format
  "The flat items of format string `fmt`: literal strings and directives."
  [fmt]
  (loop [i 0 items []]
    (if-let [k (str/index-of fmt "~" i)]
      (let [[directive end] (scan-directive fmt k)
            items (if (< i k) (conj items (subs fmt i k)) items)]
        (recur end (conj items directive)))
      (if (< i (count fmt)) (conj items (subs fmt i)) items))))

(declare nest-items)

(defn- nest-group
  "Nests the items after an opening `~{` or `~<` `open` up to its closer:
  returns the group directive and the items after it."
  [open items]
  (if (= \{ (:d open))
    (let [[body more] (nest-items items #{\}})]
      [(assoc open :body body) (rest more)])
    (loop [segments [] items items]
      (let [[segment more] (nest-items items #{\; \>})
            closer (first more)]
        (if (= \> (:d closer))
          [(assoc open :segments (conj segments segment) :colon-end (:colon closer)) (rest more)]
          (recur (conj segments segment) (rest more)))))))

(defn- nest-items
  "The nested items of flat `items` up to a directive in `closers`, and the
  items from that closer on."
  [items closers]
  (loop [out [] items (seq items)]
    (let [item (first items)]
      (cond
        (nil? items) [out nil]
        (and (map? item) (contains? closers (:d item))) [out items]
        (and (map? item) (#{\{ \<} (:d item)))
        (let [[group more] (nest-group item (rest items))] (recur (conj out group) (seq more)))
        :else (recur (conj out item) (next items))))))

(declare run-items)

(defn- run-iteration
  "Runs iteration body `body` over the seq `args` until they end or `~^`
  exits."
  [body args]
  (loop [args (seq args)]
    (when args
      (let [{more :args up :up} (run-items body args)]
        (when-not up (recur (seq more)))))))

(defn- run-block
  "Runs logical block directive `item` over the seq `args`."
  [item args]
  (let [[a b c] (:segments item)
        [prefix body suffix] (case (count (:segments item))
                               1 [nil a nil]
                               2 [(apply str a) b nil]
                               [(apply str a) b (apply str c)])]
    (start-block! prefix suffix)
    (run-items body args)
    (end-block!)))

(def ^:private newline-kinds
  "The conditional newline kind of `~_` by its `[colon at]` modifiers."
  {[false false] :linear [true false] :fill [false true] :miser [true true] :mandatory})

(defn- run-directive
  "Runs directive `item` over the seq `args`; returns {:args :up}."
  [item args]
  (case (:d item)
    \w (do (write-out (first args)) {:args (rest args)})
    \_ (do (newline! (newline-kinds [(:colon item) (:at item)])) {:args args})
    \^ {:args args :up (empty? args)}
    \% (do (flush-capture!) (write-text! *session* "\n") {:args args})
    \~ (do (flush-capture!) (write-text! *session* "~") {:args args})
    \{ (if (:at item)
         (do (run-iteration (:body item) args) {:args nil})
         (do (run-iteration (:body item) (first args)) {:args (rest args)}))
    \< (if (:at item)
         (do (run-block item args) {:args nil})
         (do (run-block item (seq (first args))) {:args (rest args)}))
    (unsupported-directive (str "~" (:d item)))))

(defn- run-items
  "Runs format `items` over the seq `args`; returns {:args :up}, the arguments
  left and whether `~^` exited."
  [items args]
  (loop [items (seq items) args args]
    (if-not items
      {:args args}
      (let [item (first items)]
        (if (string? item)
          (do (flush-capture!) (write-text! *session* item) (recur (next items) args))
          (let [result (run-directive item args)]
            (if (:up result) result (recur (next items) (:args result)))))))))

(defn formatter-out
  "Returns a function that prints its arguments to `*out*` with format string
  `format-in`, laid out by the pretty printer (#1315).

  Eager. Supports `~w` (print with `*print-pprint-dispatch*`), `~_`, `~:_`,
  `~@_` and `~:@_` (linear, fill, miser and mandatory newlines), `~^`, `~%`,
  `~~`, `~{…~}` and `~@{…~}`, and the logical blocks `~<prefix~;body~;suffix~:>`
  and `~@<…~:>`, with no parameters. Another directive throws `ex-info` with
  `{:kind :unsupported}` when the function is made, where the JVM supports all
  of cl-format."
  [format-in]
  (let [[items] (nest-items (scan-format format-in) #{})]
    (fn [& args]
      (with-pretty-writer #(run-items items args))
      nil)))

;; -- Public printing ----------------------------------------------------------

(defn- write-options
  "Returns the keyword options of `write` as a map, from alternating `pairs`."
  [pairs]
  ;; loop instead of `(apply hash-map pairs)`: variadic primitives are not
  ;; values natively (#233).
  (loop [opts {} remaining pairs]
    (if (seq remaining)
      (recur (assoc opts (first remaining) (second remaining))
             (rest (rest remaining)))
      opts)))

(defn- print-with
  "Pretty prints `object` with `dispatch` to `*out*`, or to `stream` unless it
  is true. Returns nil."
  [dispatch object stream]
  (binding [*print-pprint-dispatch* dispatch
            *out* (if (= true stream) *out* stream)]
    (with-pretty-writer #(write-out object)))
  nil)

(defn write
  "Prints `object` with the `:dispatch` function (default
  `*print-pprint-dispatch*`).

  Options are alternating keywords and values. With `:stream nil` it returns the
  printed text as a string; with `:stream` a writer it prints there, and by
  default (or `:stream true`) to `*out*`, returning nil. Eager. `:length`,
  `:level` and other options are ignored, unlike the JVM."
  [object & options]
  (let [opts (write-options options)
        dispatch (get opts :dispatch *print-pprint-dispatch*)
        stream (get opts :stream true)]
    (if (nil? stream)
      (with-out-str (print-with dispatch object true))
      (print-with dispatch object stream))))

(defn pprint
  "Prints `object` with `*print-pprint-dispatch*`, then a newline unless the
  output ends a line, and returns nil.

  The optional `writer` receives the output instead of `*out*`. With the
  default `simple-dispatch` the output is the single-line `pr` form; a
  dispatch that uses `formatter-out` is laid out at the right margin as on
  the JVM."
  ([object]
   (when-not (zero? (with-pretty-writer #(write-out object)))
     (newline)))
  ([object writer]
   (binding [*out* writer] (pprint object))))
