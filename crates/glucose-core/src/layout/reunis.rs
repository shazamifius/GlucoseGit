//! **Réunir** (union et recherche) : les fils d'une discussion, et les blocs qui voyagent ensemble.

/// Des ensembles qui se réunissent.
pub(crate) struct Reunis(Vec<usize>);

impl Reunis {
    pub(crate) fn de(n: usize) -> Self {
        Self((0..n).collect())
    }

    pub(crate) fn tete(&mut self, mut i: usize) -> usize {
        while self.0[i] != i {
            self.0[i] = self.0[self.0[i]];
            i = self.0[i];
        }
        i
    }

    pub(crate) fn joindre(&mut self, a: usize, b: usize) {
        let (a, b) = (self.tete(a), self.tete(b));
        // Le plus petit rang mène : le même résultat, quel que soit l'ordre des flèches.
        self.0[a.max(b)] = a.min(b);
    }
}
