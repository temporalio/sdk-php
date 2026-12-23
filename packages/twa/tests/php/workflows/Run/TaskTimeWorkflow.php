<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TaskTimeWorkflow
{
    #[WorkflowMethod]
    public function run(string $wait, string $comparison): \Generator
    {
        $first = Workflow::now();
        if ($wait === 'request' || $wait === 'requestEffect') {
            $job = Workflow::executeActivity('job', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
            if ($wait === 'requestEffect') {
                yield Workflow::sideEffect(static fn() => 1);
            }
            $last = Workflow::now();
            yield $job;

            if ($comparison === 'same') {
                return $first === $last;
            }

            return $first == $last;
        }
        if ($wait === 'timer') {
            yield Workflow::timer(1);
        } elseif ($wait === 'effect') {
            yield Workflow::sideEffect(static fn() => 1);
        } elseif ($wait === 'activity') {
            yield Workflow::executeActivity('job', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        }

        $last = Workflow::now();
        if ($comparison === 'equal') {
            return $first == $last;
        }
        if ($comparison === 'same') {
            return $first === $last;
        }
        if ($comparison === 'less') {
            return $first < $last;
        }
        if ($comparison === 'greater') {
            return $last > $first;
        }
        if ($comparison === 'atMost') {
            return $last <= $first;
        }

        return $first >= $last;
    }
}
