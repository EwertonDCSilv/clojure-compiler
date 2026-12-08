(ns b.macros.buildtime-clojure-string
  (:require [clojure.string :as str]))

(def ^:private string-replace-bug?
  (= "x" (str/replace "x" #"." (fn [x] "$0"))))

(defn- double-escape [x]
  (str/replace (str/replace x "\\" "\\\\") "$" "\\$"))

(defmacro fix-string-replace-bug [x]
  (if string-replace-bug?
    `(double-escape ~x)
    x))

(def build-words
  (str/join "," (map str/upper-case (str/split "a1b22c" #"\d+"))))

(def build-swapped
  (str/replace "k=v; x=y" #"(\w)=(\w)" (fn [[_ k v]] (str v "=" k))))

(def build-flags
  [(str/blank? "  ") (str/starts-with? build-words "A")
   (str/includes? build-swapped "v=k") (clojure.string/lower-case "ÀB")])

(defmacro at-build [] [build-words build-swapped build-flags (str/trim "  t  ")])

(defn -main []
  (println (fix-string-replace-bug (str "a" "$b")))
  (prn (at-build))
  (prn (str/replace "a.b.c" #"\." "/")))

(-main)
