;; cljn.pedestal.chain — execução síncrona de cadeia de interceptors (ADR-0013).
;;
;; Módulo built-in de propriedade do compilador. Um interceptor é um mapa
;; {:name k :enter fn :leave fn :error fn}; cada estágio é opcional. Um contexto
;; (mapa com :request/:response) é encadeado pela fase :enter em ordem e pela fase
;; :leave em ordem inversa. Um :response presente após um :enter termina a fase de
;; entrada (ADR-0013 §3/§10). Uma exceção em :enter/:leave vira o erro do contexto,
;; e os handlers :error dos interceptors já entrados rodam em ordem inversa; um
;; handler pode recuperar produzindo um contexto (tipicamente com :response). Não
;; há preguiça, threads ou async neste subconjunto P1.
(ns cljn.pedestal.chain)

;; INVARIANT: the interceptors entered so far are always the prefix [0, k) of the
;; interceptor vector: every interceptor reached by the :enter phase joins it,
;; whether or not it has an :enter, except one whose :enter throws, which also
;; ends the phase. The :leave/:error phase therefore walks indices k-1 down to 0
;; instead of a list of entered interceptors, and a successful chain builds no
;; control object (#673). The keys :cljn.chain/error, :cljn.chain/thrown and
;; :cljn.chain/ctx are reserved for the chain; an :enter result carrying
;; :cljn.chain/thrown is read as that :enter having thrown.

(defn- unwind
  "Fase :leave/:error: percorre os interceptors entrados, de `k`-1 até 0. Sem
  erro no contexto, roda o :leave de cada interceptor; com erro, roda o :error
  (que recebe [contexto erro] e pode recuperar devolvendo um contexto sem erro).
  Exceções em :leave/:error viram o erro do contexto. Devolve o contexto final."
  [ctx interceptors k]
  (if (zero? k)
    ctx
    (let [j (dec k)
          ic (nth interceptors j)
          err (get ctx :cljn.chain/error)]
      (if (nil? err)
        (let [h (get ic :leave)]
          (recur (if (nil? h)
                   ctx
                   (try (h ctx) (catch Throwable e (assoc ctx :cljn.chain/error e))))
                 interceptors j))
        (let [g (get ic :error)]
          (recur (if (nil? g)
                   ctx
                   (try (g (dissoc ctx :cljn.chain/error) err)
                        (catch Throwable e (assoc ctx :cljn.chain/error e))))
                 interceptors j))))))

(defn- enter-one
  "Roda o :enter `f` sobre `ctx`. Devolve o novo contexto ou, se `f` lançar, o
  contexto original com a exceção em :cljn.chain/thrown; só o caminho de erro
  aloca."
  [f ctx]
  (try (f ctx) (catch Throwable e {:cljn.chain/thrown e :cljn.chain/ctx ctx})))

(defn- enter-all
  "Fase :enter: encadeia `ctx` pelos :enter de `interceptors` a partir do índice
  `i`. Para quando um :response está presente, quando um :enter lança (o erro vai
  para o contexto e o interceptor que lançou não entra; seu próprio :error não
  trata o próprio :enter, como no Pedestal) ou ao fim, e então roda a fase
  :leave/:error sobre os `i` interceptors entrados."
  [ctx interceptors i n]
  (if (or (>= i n) (get ctx :response))
    (unwind ctx interceptors i)
    (let [f (get (nth interceptors i) :enter)
          r (if (nil? f) ctx (enter-one f ctx))
          thrown (get r :cljn.chain/thrown)]
      (if (nil? thrown)
        (recur r interceptors (inc i) n)
        (unwind (assoc (get r :cljn.chain/ctx) :cljn.chain/error thrown) interceptors i)))))

(defn execute
  "Executa a `interceptors` (vetor) sobre o `context` (mapa). Devolve o contexto
  final. Se um erro permanecer não-recuperado ao fim, ele é relançado."
  [context interceptors]
  (let [ctx (enter-all context interceptors 0 (count interceptors))
        err (get ctx :cljn.chain/error)]
    (if err
      (throw err)
      ctx)))
