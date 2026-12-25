<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedKeysWorkflow
{
    #[WorkflowMethod('SortedKeys')]
    public function run()
    {
        $results = [];
        $timers = [3 => Workflow::timer(1), 1 => Workflow::timer(2), 2 => Workflow::timer(3)];
        foreach ($timers as $seconds => $timer) {
            $timer->then(static function () use (&$results, $seconds): void {
                $results[$seconds] = [0.5, $seconds];
            });
        }
        yield Workflow::await(static function () use (&$results): bool {
            return count($results) === 2;
        });
        $reversed = $results;
        ksort($results);
        krsort($reversed);
        $names = ['b' => 1, 'B' => 2, 'ab' => 3, 'a' => 4, '_' => 5, '' => 6, 'a b' => 7];
        ksort($names);
        $names['c'] = 8;
        $empty = [];
        ksort($empty);

        return [array_keys($results), array_keys($reversed), $names, $empty];
    }
}
