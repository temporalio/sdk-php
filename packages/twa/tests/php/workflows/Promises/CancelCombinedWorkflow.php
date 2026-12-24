<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelCombinedWorkflow
{
    #[WorkflowMethod]
    public function run(string $kind)
    {
        $scope = Workflow::async(static function () {
            try {
                yield Workflow::timer(5);
            } catch (CanceledFailure) {
                yield Workflow::asyncDetached(static fn() => yield Workflow::timer(7));
            }

            return 1;
        });
        $combined = match ($kind) {
            'all' => Promise::all([$scope, Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')]),
            'any' => Promise::any([$scope, Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')]),
            'some' => Promise::some([$scope, Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')], 2),
            'race' => Promise::race([$scope, Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')]),
            'map' => Promise::map([$scope, Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')], static fn(int $value): int => $value),
            'reduce' => Promise::reduce([$scope, Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')], static fn(int $carry, int $value): int => $carry + $value, 0),
            'nested' => Promise::all([Promise::any([$scope]), Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int')]),
            'await' => Workflow::await($scope, static fn(): bool => false),
        };
        yield Workflow::timer(1);
        $combined->cancel();

        try {
            yield $combined;
        } catch (\Throwable $e) {
            return 'failed';
        }

        return $scope->isCancelled();
    }
}
