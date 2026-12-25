<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MappedWorkflow
{
    #[WorkflowMethod('Mapped')]
    public function run(array $numbers)
    {
                $hello = Workflow::newActivityStub(HelloActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
                $factor = 3;
                $promises = array_map(fn(int $number) => $hello->compose("n$number"), $numbers);
                $results = yield Promise::all($promises);

                return [
                    $results,
                    array_map(static function (int $number) use ($factor) {
                        $double = $number * 2;

                        return $double + $factor;
                    }, ['a' => 1, 5 => 2]),
                    array_map('strtoupper', ['x', 'y']),
                    array_map([$this, 'twice'], [1, 2]),
                    array_map($this->twice(...), [3]),
                    array_map(self::thrice(...), [1]),
                    array_map(strlen(...), ['abc']),
                    array_filter([1, 5, 2, 7], function (int $number) {
                        return $number > 2;
                    }),
                    array_filter(['a' => 1, 'b' => 2], fn($key) => $key !== 'a', ARRAY_FILTER_USE_KEY),
                    array_filter(['a' => 1, 'b' => 2, 'c' => 2], fn($value, $key) => $value === 2 && $key !== 'c', ARRAY_FILTER_USE_BOTH),
                    array_reduce([1, 2, 3], fn($carry, $number) => $carry + $number, 0),
                    call_user_func([$this, 'twice'], 8),
                    call_user_func_array('max', [4, 9]),
                    end($numbers),
                    reset($numbers),
                ];
    }

    private function twice(int $number): int
    {
        return $number * 2;
    }

    private static function thrice(int $number): int
    {
        return $number * 3;
    }
}
