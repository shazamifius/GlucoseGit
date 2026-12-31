//! **Relire l'histoire pendant que le scribe écrit une photo** (🐞 562). Avant, demander les textes attendait aussi les
//! images : le fichier ne bougeait plus. Il peut maintenant porter, au bout, la moitié d'une photo, qui passerait pour une fin
//! abîmée. On le lit donc **jusqu'où le scribe l'a poussé**, jamais plus loin : cela, il ne le récrit ni ne le raccourcit.

use std::fs::File;
use std::io::{BufReader, Read, Result, Seek, SeekFrom};
use std::path::PathBuf;

/// Un document, et jusqu'où le lire.
pub struct Relecture {
    pub chemin: PathBuf,
    pub fin: u64,
}

impl Relecture {
    pub fn ouvrir(&self) -> Result<Jusque> {
        let fichier = File::open(&self.chemin)?;
        let fin = self.fin.min(fichier.metadata()?.len());
        Ok(Jusque {
            lu: BufReader::new(fichier),
            fin,
            ici: 0,
        })
    }
}

/// Un fichier qui finit là.
pub struct Jusque {
    lu: BufReader<File>,
    fin: u64,
    ici: u64,
}

impl Read for Jusque {
    fn read(&mut self, ou: &mut [u8]) -> Result<usize> {
        let reste = usize::try_from(self.fin.saturating_sub(self.ici)).unwrap_or(usize::MAX);
        let combien = ou.len().min(reste);
        let lus = self.lu.read(&mut ou[..combien])?;
        self.ici += lus as u64;
        Ok(lus)
    }
}

impl Seek for Jusque {
    fn seek(&mut self, vers: SeekFrom) -> Result<u64> {
        // Relatif, le tampon garde ce qu'il a lu : l'histoire enjambe les photos ainsi.
        self.ici = match vers {
            SeekFrom::End(n) => {
                let la = self.fin.checked_add_signed(n);
                let la = la.ok_or(std::io::ErrorKind::InvalidInput)?;
                self.lu.seek(SeekFrom::Start(la))?
            }
            SeekFrom::Current(n) => {
                self.lu.seek_relative(n)?;
                (self.ici.checked_add_signed(n)).ok_or(std::io::ErrorKind::InvalidInput)?
            }
            debut @ SeekFrom::Start(_) => self.lu.seek(debut)?,
        };
        Ok(self.ici)
    }
}
