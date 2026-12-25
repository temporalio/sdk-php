<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityCancellationType;
use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancellationScopeWorkflow
{
    private $activities;
    private array $messages = ['Hello', 'Bye', 'Hola'];

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(
            Activities::class,
            ActivityOptions::new()
                ->withScheduleToCloseTimeout(100)
                ->withCancellationType(ActivityCancellationType::WAIT_CANCELLATION_COMPLETED),
        );
    }

    #[WorkflowMethod('CancellationScope')]
    public function greet(string $name)
    {
        $results = [];
        $scope = Workflow::async(
            function () use ($name, &$results) {
                foreach ($this->messages as $message) {
                    $results[] = $this->activities->composeGreeting($message, $name);
                }
            },
        );

        yield Promise::any($results);
        $scope->cancel();

        $values = [];
        foreach ($results as $promise) {
            try {
                $values[] = yield $promise;
            } catch (ActivityFailure $e) {
                if (!$e->getPrevious() instanceof CanceledFailure) {
                    throw $e;
                }
            }
        }

        return $values;
    }
}
