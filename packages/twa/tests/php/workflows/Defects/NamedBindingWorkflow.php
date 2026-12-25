<?php

declare(strict_types=1);

namespace App\Defects;

use App\Run\NamedSteps;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NamedBindingWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $steps = Workflow::newActivityStub(NamedSteps::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $closure = fn (int $a, int $b = 5) => $a * 10 + $b;
        $messages = [];
        try {
            $messages[] = $this->pair(1, b: 2, b: 3);
        } catch (\Error $error) {
            $messages[] = $error->getMessage();
        }
        try {
            $messages[] = $this->pair(1, 2, b: 3);
        } catch (\Error $error) {
            $messages[] = $error->getMessage();
        }
        try {
            $messages[] = $this->pair(...[1, 2], b: 3);
        } catch (\Error $error) {
            $messages[] = $error->getMessage();
        }
        try {
            $messages[] = $this->pair(1, ...['a' => 2]);
        } catch (\Error $error) {
            $messages[] = $error->getMessage();
        }
        try {
            $messages[] = $this->pair(1, c: 2);
        } catch (\Error $error) {
            $messages[] = $error->getMessage();
        }
        try {
            $messages[] = self::single(1, a: 2);
        } catch (\Error $error) {
            $messages[] = $error->getMessage();
        }
        try {
            $messages[] = $closure(1, a: 2);
        } catch (\Error $error) {
            $messages[] = $error->getMessage();
        }
        try {
            $messages[] = (new NamedPoint(1, x: 2))->x;
        } catch (\Error $error) {
            $messages[] = $error->getMessage();
        }
        try {
            $messages[] = yield $steps->finish('a', count: 1, count: 2);
        } catch (\Error $error) {
            $messages[] = $error->getMessage();
        }

        return $messages;
    }

    private function pair(int $a, int $b = 5): int
    {
        return $a * 10 + $b;
    }

    private static function single(int $a): int
    {
        return $a;
    }
}
