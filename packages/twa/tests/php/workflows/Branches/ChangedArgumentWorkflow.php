<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangedArgumentWorkflow
{
    #[WorkflowMethod('ChangedArgument')]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);
        $i = 1;
        try {
            yield Workflow::executeActivity('pay', [], $options);
        } catch (\Throwable $error) {
            $first = $this->isLong($error->getMessage(), $i++) ? $this->id($i++) : $this->id($i++) + 10;
            $second = $this->isLong($error->getMessage(), $i++) ? 0 : 1;
            if ($i === 4 && \in_array($first, [2, 12], true) && $second < 2) {
                yield Workflow::executeActivity('right', [], $options);
            } else {
                yield Workflow::executeActivity('wrong', [], $options);
            }
        }
    }

    private function isLong(string $text, int $length): bool
    {
        if ($text === 'none') {
            return false;
        }

        return \strlen($text) > $length;
    }

    private function id(int $value): int
    {
        return $value;
    }
}
