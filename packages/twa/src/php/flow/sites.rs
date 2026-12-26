use crate::graph::FunctionId;
use crate::php::site::{Range, Site};
use foldhash::HashMap;
use mago_span::{HasSpan, Span};

const WRITERS: [&str; 2] = ["::__set", "::offsetSet"];

pub struct Sites<'b> {
    sites: Vec<&'b Site>,
    first: u32,
    places: HashMap<Range, Vec<u32>>,
}

impl<'b> Sites<'b> {
    pub fn of(caller: FunctionId, before: &[Site], sites: &'b [Site]) -> Self {
        let is_here = |site: &&Site| site.caller == caller;
        let first = before.iter().filter(is_here).count() as u32;
        let sites: Vec<_> = sites.iter().filter(is_here).collect();
        let mut places = HashMap::<_, Vec<_>>::default();
        for (number, site) in (first..).zip(&sites) {
            places.entry(site.range).or_default().push(number);
        }
        Self {
            sites,
            first,
            places,
        }
    }

    pub fn site(&self, number: u32) -> &'b Site {
        self.sites[(number - self.first) as usize]
    }

    pub fn writes(&self, number: u32) -> bool {
        let name = &self.site(number).name;
        WRITERS.iter().any(|writer| name.ends_with(writer))
    }

    pub fn take(&mut self, at: Span) -> Vec<u32> {
        self.places.remove(&range(at)).unwrap_or_default()
    }

    pub fn take_first(&mut self, at: Span) -> Option<u32> {
        let numbers = self.places.get_mut(&range(at))?;
        (!numbers.is_empty()).then(|| numbers.remove(0))
    }

    pub fn take_before(&mut self, at: &impl HasSpan, site: u32) -> Vec<u32> {
        let numbers = self.places.get_mut(&range(at.span()));
        numbers.map_or(vec![], |numbers| {
            let end = numbers.partition_point(|number| *number < site);
            numbers.drain(..end).collect()
        })
    }

    pub fn within(&self, span: Span) -> impl Iterator<Item = u32> {
        let (start, end) = range(span);
        let numbered = (self.first..).zip(&self.sites);
        let inside = numbered.filter(move |(_, site)| start <= site.range.0 && site.range.1 <= end);
        inside.map(|(number, _)| number)
    }

    pub fn left(&mut self) -> Vec<u32> {
        let places = std::mem::take(&mut self.places);
        let mut numbers: Vec<_> = places.into_values().flatten().collect();
        numbers.sort_unstable();
        numbers
    }
}

pub fn range(span: Span) -> Range {
    (span.start.offset, span.end.offset)
}
