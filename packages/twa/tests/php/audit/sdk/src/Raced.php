<?php

declare(strict_types=1);

namespace Example\Sdk;

use React\Promise\Deferred;
use React\Promise\PromiseInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Raced
{
    private function relayed(PromiseInterface $promise): PromiseInterface
    {
        return $promise->then(static fn(string $text): string => $text);
    }

    #[WorkflowMethod]
    public function run()
    {
        $deferred = new Deferred();
        $deferred->resolve('ready');

        return yield $this->relayed($deferred->promise());
    }
}
