(ns extreme
  "Extreme inputs for rewrite-clj: deep nesting, huge collections, very long
  tokens, Unicode outside the BMP, unusual line endings, numeric limits,
  long reader-macro chains and malformed source.

  Usage: `07_extreme.clj CASE` runs one case; `07_extreme.clj list` prints the
  case names. Every case prints compact results (counts and digests) so that a
  huge input does not produce a huge output."
  (:require [clojure.string :as str]
            [rewrite-clj.node :as n]
            [rewrite-clj.paredit :as pe]
            [rewrite-clj.parser :as p]
            [rewrite-clj.zip :as z]
            [rct.support :as s]))

(defn nested
  "Text with `depth` levels of `open`/`close` around `leaf`."
  [depth open close leaf]
  (str (s/repeat-str depth open) leaf (s/repeat-str depth close)))

(defn spaced
  "The numbers below `n` joined by single spaces."
  [n]
  (str/join " " (range n)))

(defn depth-of
  "How many `z/down` steps from the first node reach a leaf."
  [zloc]
  (count (take-while some? (iterate z/down zloc))))

(defn walk-count
  "How many locations `z/next` visits from `zloc`."
  [zloc]
  (count (take-while (complement z/end?) (iterate z/next zloc))))

(defn parse-summary
  "Prints the round trip, the node length and the text digest of `text`."
  [label text]
  (s/show (str label " roundtrip") #(= text (n/string (p/parse-string-all text))))
  (s/show (str label " length") #(n/length (p/parse-string-all text)))
  (s/show (str label " digest") #(s/digest (n/string (p/parse-string-all text)))))

(defn deep
  "Deep nesting of one bracket kind: parse, depth, s-expression depth and edit."
  [depth open close]
  (let [text (nested depth open close "x")]
    (parse-summary "deep" text)
    (s/show "zip-depth" #(depth-of (z/of-string text)))
    (s/show "walk" #(walk-count (z/of-string text)))
    (s/show "edit-leaf" #(s/digest (z/root-string (z/replace (z/find-value (z/of-string text) z/next 'x) 'y))))))

(defn sexpr-depth
  "How many times `first` can be applied to `x` before reaching a non-collection."
  [x]
  (count (take-while coll? (iterate first x))))

(defn case-deep-mixed
  "Alternating list, vector, map and set brackets, 2000 levels deep."
  []
  (let [opens ["(" "[" "{:k " "#{"]
        closes [")" "]" "}" "}"]
        text (str (str/join (for [i (range 2000)] (opens (mod i 4))))
                  "x"
                  (str/join (for [i (reverse (range 2000))] (closes (mod i 4)))))]
    (parse-summary "mixed" text)
    (s/show "walk" #(walk-count (z/of-string text)))
    (s/show "sexpr-depth" #(sexpr-depth (z/sexpr (z/of-string text))))))

(defn case-wide-vector
  "A vector with 100000 numbers: count, sum and every 1000th element edited."
  []
  (let [text (str "[" (spaced 100000) "]")
        zloc (z/of-string text)]
    (parse-summary "wide" text)
    (s/show "children" #(count (n/children (z/node zloc))))
    (s/show "sum" #(reduce + (z/sexpr zloc)))
    (s/show "edit-every-1000"
            #(s/digest (z/root-string
                        (loop [loc (z/down zloc) i 0]
                          (let [loc' (if (zero? (mod i 1000)) (z/replace loc :hit) loc)
                                nxt (z/right loc')]
                            (if nxt (recur nxt (inc i)) loc'))))))))

(defn case-huge-map
  "A map literal with 20000 entries: count, last value and an assoc."
  []
  (let [text (str "{" (str/join " " (for [i (range 20000)] (str ":k" i " " i))) "}")
        zloc (z/of-string text)]
    (parse-summary "map" text)
    (s/show "count" #(count (z/sexpr zloc)))
    (s/show "get-last" #(z/sexpr (z/get zloc :k19999)))
    (s/show "assoc" #(s/digest (z/root-string (z/assoc zloc :new 1))))))

(defn case-long-string
  "A one-megabyte string literal, then the same with every escape."
  []
  (parse-summary "plain" (str "\"" (s/repeat-str 1000000 "a") "\""))
  (parse-summary "escapes" (str "\"" (s/repeat-str 20000 "\\t\\n\\\"\\\\\\u0041") "\""))
  (s/show "sexpr-length" #(count (z/sexpr (z/of-string (str "\"" (s/repeat-str 1000000 "a") "\""))))))

(defn case-long-tokens
  "A 100000-character symbol, keyword and number."
  []
  (doseq [[label text] [["symbol" (s/repeat-str 100000 "s")]
                        ["keyword" (str ":" (s/repeat-str 100000 "k"))]
                        ["ns-symbol" (str (s/repeat-str 5000 "a.") "b/c")]
                        ["bigint" (str (s/repeat-str 5000 "9") "N")]
                        ["long-digits" (s/repeat-str 5000 "7")]]]
    (parse-summary label text)
    (s/show (str label " sexpr") #(s/digest (pr-str (z/sexpr (z/of-string text)))))))

(defn case-many-comments
  "Ten thousand comment lines around three forms."
  []
  (let [text (str/join "\n" (concat (for [i (range 5000)] (str ";; comment " i))
                                    ["(a)" "#_ (b)" "(c)"]
                                    (for [i (range 5000)] (str "; tail " i))))]
    (parse-summary "comments" text)
    (s/show "top-level" #(frequencies (map n/tag (n/children (p/parse-string-all text)))))
    (s/show "sexprs" #(n/sexprs (n/children (p/parse-string-all text))))))

(defn case-unicode
  "Accents, CJK, combining marks, emoji outside the BMP and Unicode identifiers."
  []
  (doseq [[label text] [["string" "\"héllo 世界 🎉 e\u0301 \uD834\uDD1E\""]
                        ["symbols" "(λ → ∀x ñandú 変数 🎉)"]
                        ["keywords" ":ñ :世界/界 :🎉"]
                        ["chars" "\\é \\世 \\u00e9 \\uD83C"]
                        ["comment" "; 注释 🎉\n(x)"]]]
    (parse-summary label text)
    (s/show (str label " lengths") #(mapv n/length (n/children (p/parse-string-all text))))
    (s/show (str label " sexprs") #(n/sexprs (n/children (p/parse-string-all text))))))

(defn case-line-endings
  "CRLF, lone CR, form feed, tab, NBSP and em space as separators, with positions."
  []
  (doseq [[label text] [["crlf" "(a\r\n b)\r\n(c)"]
                        ["cr" "(a\r b)\r(c)"]
                        ["formfeed" "(a\fb)"]
                        ["tab" "(a\tb\t\tc)"]
                        ["nbsp" "(a\u00a0b)"]
                        ["em-space" "(a\u2003b)"]
                        ["bom" "\uFEFF(a)"]]]
    (parse-summary label text)
    (s/show (str label " tags") #(mapv n/tag (n/children (first (n/children (p/parse-string-all text))))))
    (s/show (str label " positions")
            #(mapv z/position (take-while (complement z/end?)
                                          (iterate z/next (z/of-string text {:track-position? true})))))))

(defn case-numbers
  "Numeric literals at and beyond the limits of long, double and the radixes."
  []
  (doseq [text ["9223372036854775807" "-9223372036854775808" "9223372036854775808"
                "-9223372036854775809" "123456789012345678901234567890N" "0.0" "-0.0"
                "1e308" "1e309" "4.9e-324" "1e-400" "##NaN" "##Inf" "##-Inf" "017" "0777"
                "36rZZ" "2r1111" "-0x7FFFFFFFFFFFFFFF" "0xFFFFFFFFFFFFFFFFF" "1/3" "-10/4" "0/5"
                "1.0M" "1e10M" "-1.5e-10M" "+5" "+0x10" "1N" "-0N" "00" "08"]]
    (s/show (pr-str text) #(let [v (z/sexpr (z/of-string text))] [(pr-str v) (n/string (p/parse-string text))]))))

(defn case-chars-strings
  "Every character-literal family and the string escapes, octal included."
  []
  (doseq [text ["\\a" "\\(" "\\)" "\\;" "\\\"" "\\\\" "\\space" "\\tab" "\\formfeed"
                "\\backspace" "\\return" "\\newline" "\\u0000" "\\uFFFF" "\\o0" "\\o377" "\\λ"
                "\"\\t\\b\\f\\r\\n\\\\\\\"\\u0041\"" "\"\\0\\7\\377\"" "\"line1\nline2\""]]
    (s/show (pr-str text) #(let [v (z/sexpr (z/of-string text))] [(pr-str v) (n/length (p/parse-string text))]))))

(defn case-reader-chains
  "Long chains of metadata, uneval, quote and deref prefixes."
  []
  (doseq [[label text] [["meta-500" (str (s/repeat-str 500 "^:m ") "x")]
                        ["meta-map-200" (str (s/repeat-str 200 "^{:a 1} ") "y")]
                        ["uneval-300" (str (s/repeat-str 300 "#_ ") (s/repeat-str 300 "z ") "kept")]
                        ["quote-500" (str (s/repeat-str 500 "'") "q")]
                        ["deref-500" (str (s/repeat-str 500 "@") "a")]
                        ["var-quote" (str (s/repeat-str 200 "'") "#'v")]]]
    (parse-summary label text)
    (s/show (str label " walk") #(walk-count (z/of-string text)))
    (s/show (str label " sexpr") #(s/digest (pr-str (n/sexprs (n/children (p/parse-string-all text))))))))

(defn case-macro-syntax
  "Nested syntax-quote, reader conditionals, tagged literals, #= and #!."
  []
  (doseq [text ["`(a `(b `(c ~(d ~(e ~@f)))))"
                "#?(:clj #?(:clj [1 #?@(:clj [2 3])] :cljs 0) :default 9)"
                "#?@(:clj [1 2] :cljs [3])"
                "#foo/bar [1 2] #inst \"bad\" #js {:a 1}"
                "#=(+ 1 2)"
                "#! shebang line\n(x)"
                "#:a{:b 1 :c/d 2 :_/e 3} #::alias{:f 4}"
                "#(+ %1 %& (#(str %) 1))"
                "(fn* [p1__1#] (inc p1__1#))"]]
    (parse-summary (pr-str text) text)
    (s/show "  tags" #(mapv n/tag (n/children (p/parse-string-all text))))
    (s/show "  sexprs" #(n/sexprs (n/children (p/parse-string-all text))))))

(defn case-malformed
  "Malformed and borderline source: each parse and s-expression may throw."
  []
  (doseq [text ["(" ")" "[}" "\"unterminated" "#{1 1}" "{:a}" "\\" "#" "::" ":" "1/0" "0x"
                "#?(:clj)" "^" "#_" "~@" "\\uZZZZ" "#\"[\"" "1.2.3" "#{" "(((" "]]]"
                "#:{:a 1}" "#^" "\\o400" "'" "@" "`" "#?" "#?(" ":a/" "/" "a/" "a//b"]]
    (s/show (pr-str text) #(n/string (p/parse-string-all text)))
    (s/show "  sexprs" #(n/sexprs (n/children (p/parse-string-all text))))))

(defn case-empty-inputs
  "Empty and whitespace-only sources."
  []
  (doseq [text ["" " " "\n\n\n" ",,,," ";" "#_ x" "\t\r\n" "; only a comment"]]
    (s/show (pr-str text) #(let [node (p/parse-string-all text)]
                             [(n/string node) (mapv n/tag (n/children node)) (n/sexprs (n/children node))]))
    (s/show "  of-string" #(z/tag (z/of-string text)))))

(defn case-long-line-positions
  "One 50000-token line with position tracking."
  []
  (let [text (str "[" (spaced 50000) "]")
        zloc (z/of-string text {:track-position? true})]
    (s/show "last-position" #(z/position (z/rightmost (z/down zloc))))
    (s/show "span" #(z/position-span zloc))
    (s/show "by-pos" #(z/string (z/find-last-by-pos zloc [1 100000])))))

(defn case-many-edits
  "Every token of a 5000-element vector replaced through the zipper."
  []
  (let [text (str "[" (spaced 5000) "]")]
    (s/show "replace-all"
            #(s/digest (z/root-string
                        (loop [loc (z/down (z/of-string text))]
                          (let [loc' (z/edit loc (fn [x] (* 2 x)))
                                nxt (z/right loc')]
                            (if nxt (recur nxt) loc'))))))
    (s/show "prewalk-10k"
            #(s/digest (z/root-string
                        (z/prewalk (z/of-string (str "[" (str/join " " (repeat 2500 "(1 [2 3])")) "]"))
                                   (fn [loc] (number? (s/attempt (fn [] (z/sexpr loc)))))
                                   (fn [loc] (z/edit loc inc))))))
    (s/show "remove-half"
            #(s/digest (z/root-string
                        (loop [loc (z/down (z/of-string text)) i 0]
                          (let [loc' (if (even? i) (z/remove loc) loc)
                                nxt (z/right loc')]
                            (if nxt (recur nxt (inc i)) loc'))))))))

(defn case-paredit-deep
  "Paredit operations at the innermost point of a 300-level nesting."
  []
  (let [text (nested 300 "[" "]" "1 2 3")
        inner #(z/find-value (z/of-string text) z/next 2)]
    (doseq [[label f] [["slurp" #(pe/slurp-forward-into % {:from :parent})]
                       ["barf" pe/barf-forward]
                       ["raise" pe/raise]
                       ["splice" pe/splice]
                       ["wrap" #(pe/wrap-around % :list)]
                       ["split" pe/split]
                       ["kill" pe/kill]]]
      (s/show label #(s/digest (z/root-string (f (inner))))))))

(defn case-big-walk
  "A generated tree of about 60000 nodes walked and counted by tag."
  []
  (let [text (str "(" (str/join " " (repeat 3000 "[a {:b (c #{d}) :e \"f\"} 'g @h ^:i j]")) ")")
        zloc (z/of-string text)]
    (s/show "walk" #(walk-count zloc))
    (s/show "tags" #(frequencies (map z/tag (take-while (complement z/end?) (iterate z/next zloc)))))
    (parse-summary "tree" text)))

(def cases
  "Case names, in run order, and their functions."
  [["deep-list-1000" #(deep 1000 "(" ")")]
   ["deep-list-5000" #(deep 5000 "(" ")")]
   ["deep-vector-10000" #(deep 10000 "[" "]")]
   ["deep-mixed-2000" case-deep-mixed]
   ["wide-vector-100k" case-wide-vector]
   ["huge-map-20k" case-huge-map]
   ["long-string-1m" case-long-string]
   ["long-tokens" case-long-tokens]
   ["many-comments-10k" case-many-comments]
   ["unicode" case-unicode]
   ["line-endings" case-line-endings]
   ["numbers" case-numbers]
   ["chars-strings" case-chars-strings]
   ["reader-chains" case-reader-chains]
   ["macro-syntax" case-macro-syntax]
   ["malformed" case-malformed]
   ["empty-inputs" case-empty-inputs]
   ["long-line-positions" case-long-line-positions]
   ["many-edits" case-many-edits]
   ["paredit-deep-300" case-paredit-deep]
   ["big-walk-60k" case-big-walk]])

(let [arg (first *command-line-args*)]
  (if (or (nil? arg) (= arg "list"))
    (doseq [[name _] cases] (println name))
    (let [[name f] (first (filter #(= arg (first %)) cases))]
      (if f
        (do (println "case" name) (f))
        (println "unknown case" arg)))))
