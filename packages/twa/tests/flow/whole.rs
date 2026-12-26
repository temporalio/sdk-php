use crate::tree::tree;

const CODE: &str = "<?php
namespace App;

use Temporal\\Workflow;
use Temporal\\Exception\\Failure\\ActivityFailure;
use Temporal\\Exception\\Failure\\CanceledFailure;

final class Import
{
    private array $running = [];
    private bool $isStopped = false;

    public function __construct(private readonly \\Closure $load, private $saga) {}

    public function run(array $files, int $limit = 5)
    {
        $tries = 0;
        again:
        try {
            foreach ($files as $name => $file) {
                if (count($this->running) >= $limit) {
                    yield Workflow::await(fn () => $this->running === [] || $this->isStopped);
                }
                if ($this->isStopped) {
                    break;
                }
                $this->running[$name] = $this->start($file);
            }
            $result = yield from $this->finish($this->running);
        } catch (ActivityFailure $e) {
            if ($tries++ < 3) {
                goto again;
            }
            throw $e;
        } catch (CanceledFailure) {
            yield $this->saga->compensate();
            return null;
        } finally {
            $this->running = [];
        }

        return $result;
    }

    private function start($file) { return ($this->load)($file); }
    private function finish(array $running): \\Generator { return yield $running; }
}
";

#[test]
fn a_method_with_a_try_a_loop_and_a_jump() {
    assert_eq!(
        tree("App\\Import::run", CODE),
        "17 tries = _
18 label again
19 try
  20 each `$files` <files>
    20 file = files[]
    20 name = ?
    21 #0 count(this.running)
    21 if `count($this->running) >= $limit` <limit, this.running, #0>
      22 #1 Temporal\\Workflow::await({closure:App\\Import::run:22})
      22 ~0 yield #1
    24 if `$this->isStopped` <this.isStopped>
      25 break 1
    27 #2 App\\Import::start(file) on this
    27 this.running[] = #2
  29 #8 App\\Import::finish(this.running) on this
  29 #3 Generator::rewind()
  29 #4 Generator::valid()
  29 #5 Generator::current()
  29 #6 Generator::key()
  29 #7 Generator::next()
  29 ~1 yield from #8
  29 result = ~1
30 catch Temporal\\Exception\\Failure\\ActivityFailure e
  31 tries = _
  31 if `$tries++ < 3` <tries>
    32 goto again
  34 throw caught 0
35 catch Temporal\\Exception\\Failure\\CanceledFailure
  36 #9 mixed::compensate() on this.saga
  36 ~2 yield #9
  37 return _
finally
  39 this.running = []
42 return result <result>
"
    );
}

#[test]
fn a_condition_in_an_arrow_function_tells_the_names_that_it_reads() {
    let name = "{closure:App\\Import::run:22}";
    assert_eq!(
        tree(name, CODE),
        "22 return _ <this.isStopped, this.running>
"
    );
}

#[test]
fn a_constructor_with_properties_writes_them() {
    assert_eq!(
        tree("App\\Import::__construct", CODE),
        "13 this.load = load
13 this.saga = saga
"
    );
}
