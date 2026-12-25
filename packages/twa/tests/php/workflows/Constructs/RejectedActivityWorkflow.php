<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RejectedActivityWorkflow
{
    #[WorkflowMethod('RejectedActivity')]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);
        $plain = Workflow::newActivityStub(PlainInterface::class, $options);
        $hello = Workflow::newActivityStub(HelloActivities::class, $options);
        $messages = [];
        try {
            $messages[] = yield $plain->greet('Ann');
        } catch (\BadMethodCallException $error) {
            $messages[] = $error->getMessage();
        }
        try {
            $messages[] = yield $hello->missing('Ann');
        } catch (\BadMethodCallException $error) {
            $messages[] = $error->getMessage();
        }

        return $messages;
    }
}
