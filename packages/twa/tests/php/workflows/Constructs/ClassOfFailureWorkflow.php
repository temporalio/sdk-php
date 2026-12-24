<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClassOfFailureWorkflow
{
    #[WorkflowMethod('ClassOfFailure')]
    public function run()
    {
        try {
            yield Workflow::executeChildWorkflow('Child', [], null, 'string');
        } catch (\Exception $failure) {
            $result = [$failure::class === \Exception::class, \Exception::class == $failure::class];
            $previous = $failure->getPrevious();
            $result[] = $previous::class !== CanceledFailure::class;

            return $previous::class === ApplicationFailure::class ? [...$result, 'application'] : $result;
        }

        return (new \Exception('a'))->getPrevious()::class === ApplicationFailure::class;
    }
}
