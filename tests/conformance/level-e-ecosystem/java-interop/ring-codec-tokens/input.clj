(ns e.java-interop.ring-codec-tokens
  (:import clojure.lang.MapEntry
           java.net.URLDecoder
           (java.util StringTokenizer NoSuchElementException)))

;; Shapes of ring.util.codec 1.2.0 form decoding: StringTokenizer, MapEntry. and
;; String.contains. `tokenized` reduces with a loop, as the native compiler does
;; not reify clojure.lang.IReduceInit yet (#462).

(defn tokens [s delim]
  (let [tokenizer (StringTokenizer. s delim)]
    (loop [result []]
      (if (.hasMoreTokens tokenizer)
        (recur (conj result (.nextToken tokenizer)))
        result))))

(def kv-separator (int \=))

(defn split-key-value-pair [s]
  (let [i (.indexOf s kv-separator)]
    (cond
      (pos? i)  (MapEntry. (.substring s 0 i) (.substring s (inc i)))
      (zero? i) (MapEntry. "" (.substring s (inc i)))
      :else     (MapEntry. s ""))))

(defn form-encoded-chars? [s]
  (or (.contains s "+") (.contains s "%")))

(defn form-decode-str [encoded]
  (if (form-encoded-chars? encoded)
    (try (URLDecoder/decode encoded "UTF-8") (catch Exception _ nil))
    encoded))

(defn assoc-conj [m k v]
  (assoc m k (if-let [cur (get m k)] (if (vector? cur) (conj cur v) [cur v]) v)))

(defn form-decode-map [encoded]
  (reduce (fn [m param]
            (let [kv (split-key-value-pair param)
                  k (form-decode-str (key kv))
                  v (form-decode-str (val kv))]
              (if (and k v) (assoc-conj m k v) m)))
          {}
          (tokens encoded "&")))

;; StringTokenizer: delimiters as a character set, empty tokens skipped.
(println (tokens "a=1&b=2" "&") (tokens "&&a=1&&b=2&" "&") (tokens "" "&") (tokens "&&&" "&"))
(println (tokens "a;b&c" "&;") (tokens "no-delims" "&") (tokens " x  y " " ") (tokens "a=b" ""))
(let [tk (StringTokenizer. "a" "&")]
  (println (.hasMoreTokens tk) (.nextToken tk) (.hasMoreTokens tk)
           (try (.nextToken tk) (catch NoSuchElementException e [:nsee (.getMessage e)]))))

;; MapEntry.: key and val, a two-item vector.
(let [e (MapEntry. "k" "v")]
  (println (key e) (val e) e (vector? e) (count e) (= e ["k" "v"])))
(println (split-key-value-pair "a=b=c") (split-key-value-pair "=x") (split-key-value-pair "x")
         (split-key-value-pair ""))

;; String.contains with a string argument.
(println (.contains "a+b" "+") (.contains "ab" "") (.contains "ab" "c") (.contains "" "")
         (.contains "😀x" "x") (.contains "ab" "ab") (.contains "ab" "abc"))

;; ring.util.codec form-decode-map.
(println (form-decode-map "a=1&b=2&a=3&a=4") (form-decode-map "q=a+b%26c&empty=&=v&flag"))
(println (form-decode-map "") (form-decode-map "&&x=%C3%A9&") (form-decode-map "bad=%zz&ok=1"))
