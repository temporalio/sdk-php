<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ListedClassWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Shop::activities()->deploy();
        } catch (\Throwable $failure) {
            return [
                $this->isListed($failure, [\LogicException::class, OrderRefused::class]),
                $this->isListed($failure, [\LogicException::class, ActivityFailure::class]),
                $this->isListed($failure->getPrevious(), [ActivityFailure::class, ApplicationFailure::class]),
                $this->isListed($failure->getPrevious()->getPrevious(), [\Throwable::class]),
            ];
        }
    }

    private function isListed(?\Throwable $failure, array $classes): bool
    {
        foreach ($classes as $class) {
            if ($failure instanceof $class) {
                return true;
            }
        }

        return false;
    }
}
