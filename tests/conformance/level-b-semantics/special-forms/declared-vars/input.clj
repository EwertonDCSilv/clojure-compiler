(ns app.main)

(declare only-declared later)
(declare ^:dynamic *level*)

(defn uses-later [] (later 2))

(defn later [x] (* x 10))

(println (bound? #'only-declared) (.isBound #'only-declared) (.hasRoot #'only-declared))
(println #'only-declared (var? #'only-declared) (= #'only-declared #'only-declared))
(println (uses-later) (bound? #'later))
(println (bound? #'*level*))
(println (binding [*level* 3] [*level* (bound? #'*level*) (thread-bound? #'*level*)]))
(println (bound? #'*level*))
(alter-var-root #'only-declared (constantly :rooted))
(println only-declared (bound? #'only-declared))
