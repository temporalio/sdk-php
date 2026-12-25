<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RepeatedClosureWorkflow
{
    #[WorkflowMethod('RepeatedClosure')]
    public function run()
    {
        $pick = static function (int $number): ?int {
            if ($number === 1) {
                $kept = 5;
            }

            return $kept ?? null;
        };
        $results = \array_map(static function (int $number): ?int {
            if ($number === 1) {
                $kept = 6;
            }

            return $kept ?? null;
        }, [1, 2]);
        for ($number = 1; $number < 3; $number++) {
            $results[] = $pick($number);
        }
        yield Workflow::timer(1);

        return $results;
    }
}
