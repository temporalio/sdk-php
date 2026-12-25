<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;

abstract class BatchedWorkflow
{
    abstract protected function activities(): string;

    abstract protected function batch(object $activities, int $offset): mixed;

    protected function process(): \Generator
    {
        $activities = Workflow::newActivityStub($this->activities(), ActivityOptions::new()->withStartToCloseTimeout(5));
        $processed = 0;
        while ($processed < 2) {
            try {
                $result = yield $this->batch($activities, $processed);
            } catch (ActivityFailure $failure) {
                break;
            }

            $processed += $result->processed;
            if ($result->isLast) {
                break;
            }
        }

        return $processed;
    }
}
