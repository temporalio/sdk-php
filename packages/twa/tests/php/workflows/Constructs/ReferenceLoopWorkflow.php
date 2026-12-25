<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferenceLoopWorkflow
{
    private array $log = [];

    #[WorkflowMethod('ReferenceLoop')]
    public function run(int $given)
    {
        $counters = [];
        for ($i = 0; $i < 2; $i++) {
            $sum = $i;
            $counters[] = static function () use (&$sum, &$given, &$new): int {
                $new = ($new ?? 0) + 1;
                $given++;

                return ++$sum;
            };
        }
        foreach ($counters as $counter) {
            $this->log[] = $counter();
        }
        $isReady = false;
        Workflow::timer(1)->then(function () use (&$isReady): void {
            $isReady = true;
        });
        yield Workflow::timer(2);
        yield Workflow::await(static function () use (&$isReady): bool {
            return $isReady;
        });
        $this->log[] = [$sum, $given, $new];
        yield from $this->part(1);
        yield from $this->part(2);
        foreach ([3, 4] as $n) {
            yield from $this->part($n);
        }

        return $this->log;
    }

    private function part(int $n): \Generator
    {
        $done = 0;
        $finish = function () use (&$done, $n): \Generator {
            yield Workflow::timer($n);
            $done += $n;
        };
        yield Workflow::async($finish);
        $this->log[] = $done;
        yield Workflow::async($finish);
        $this->log[] = $done;
    }
}
