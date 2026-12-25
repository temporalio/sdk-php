<?php

declare(strict_types=1);

namespace App\Constructs;

use React\Promise\PromiseInterface;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullableEnumWorkflow
{
    private ?Suit $suit = null;
    private ?PromiseInterface $answer = null;

    #[WorkflowMethod('NullableEnum')]
    public function run(?string $value)
    {
        $this->answer = Workflow::executeActivity('ask', [], null, 'string');
        $answer = Suit::from(yield $this->answer);
        yield Workflow::await(fn(): bool => $this->suit === null);
        $before = $this->letter();
        $this->suit = $answer;
        try {
            $given = Suit::from($value);
        } catch (\TypeError) {
            return [$before, $this->letter(), 'no text'];
        }

        return [$before, $this->letter(), $given->value];
    }

    private function letter(): ?string
    {
        return $this->suit->value;
    }
}
