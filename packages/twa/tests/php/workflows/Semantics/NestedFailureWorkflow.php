<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedFailureWorkflow
{
    private array $steps = [];

    #[WorkflowMethod]
    public function run()
    {
        try {
            yield $this->outer();
        } catch (\LogicException $exception) {
            return [$exception->getMessage(), $this->steps];
        }

        return ['done', $this->steps];
    }

    private function outer()
    {
        try {
            yield $this->inner();
        } catch (\DomainException) {
            throw new \LogicException('second');
        } finally {
            $this->steps[] = 'outer';
        }
    }

    private function inner()
    {
        try {
            yield Shop::activities()->ship();
        } catch (\Throwable) {
            throw new \DomainException('first');
        } finally {
            $this->steps[] = 'inner';
        }
    }
}
