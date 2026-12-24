<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NamedInstanceOfWorkflow
{
    #[WorkflowMethod('NamedInstanceOf')]
    public function run()
    {
                $hello = Workflow::newActivityStub(HelloActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
                try {
                    return yield $hello->compose('Ann');
                } catch (ActivityFailure $failure) {
            $name = CanceledFailure::class;

                    return [
                        self::find($failure, ApplicationFailure::class) !== null,
                        self::find($failure, TimeoutFailure::class) !== null,
                        $failure->getPrevious() instanceof $name,
                        5 instanceof $name,
                    ];
                }
    }

    private static function find(\Throwable $failure, string $class): ?\Throwable
    {
        $previous = $failure->getPrevious();
        while ($previous !== null) {
            if ($previous instanceof $class) {
                return $previous;
            }
            $previous = $previous->getPrevious();
        }

        return null;
    }
}
