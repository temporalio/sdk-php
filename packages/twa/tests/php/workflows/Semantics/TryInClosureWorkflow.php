<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Promise;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TryInClosureWorkflow
{
    private array $log = [];

    #[WorkflowMethod('TryInClosure')]
    public function run()
    {
        $nested = function () {
            try {
                try {
                    return 'left';
                } finally {
                    $this->log[] = 'inner';
                    throw new \DomainException('thrown');
                }
            } catch (\DomainException $error) {
                return $error->getMessage();
            } finally {
                $this->log[] = 'outer';
            }
        };
        $result = [$nested(), $this->log];
        try {
            $result[] = $nested();
            throw new \LogicException('after');
        } catch (\LogicException $error) {
            $result[] = $error->getMessage();
        }
        $result[] = yield Promise::resolve(1)->then(function (int $value) {
            $guarded = function () {
                try {
                    throw new \DomainException('callback');
                } catch (\DomainException $error) {
                    return $error->getMessage();
                }
            };

            return $guarded();
        });

        return $result;
    }
}
