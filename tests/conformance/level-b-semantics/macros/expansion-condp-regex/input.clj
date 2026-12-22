;; Macro bodies run in the build-time interpreter, which provides condp,
;; re-find, Integer/parseInt and data literals called as functions (#1055).
(defn- jdk-major [version]
  (Integer/parseInt (or (re-find #"\d+" version) "0")))

(defn- os-family [os-name]
  (condp re-find (clojure.string/lower-case os-name)
    #"win" :win
    #"mac" :mac
    #"(nix|nux|aix)" :linux
    :unknown))

(defmacro expansion-facts []
  (list 'quote
        [(condp = 2 1 :um 2 :dois :outro)
         (condp = 9 1 :um :outro)
         (condp some [1 2 3] #{0 6} :>> inc #{1 2} :>> #(* % 10))
         (clojure.core/condp < 5 10 :big 1 :small)
         (re-find #"\d+" "jdk-21")
         (re-find #"(\d+)-(x)?" "a 12- b")
         (clojure.core/re-find #"z" "abc")
         (Integer/parseInt "21")
         (Integer/parseInt "-ff" 16)
         (java.lang.Integer/parseInt "+7")
         (jdk-major "17.0.2")
         (os-family "Linux")
         (os-family "Mac OS X")
         (os-family "Plan 9")
         (#{:a} :a)
         (#{:a} :b)
         ({:a 1} :a)
         ({:a 1} :b 2)
         ([10 20] 1)
         (filter #{2 3} [1 2 3 4])]))

(prn (expansion-facts))
