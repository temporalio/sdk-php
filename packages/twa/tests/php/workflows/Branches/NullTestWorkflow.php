<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullTestWorkflow
{
    private ?string $label = null;

    #[WorkflowMethod]
    public function run(string $form)
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        $text = (string) $price;
        $texts = [$text];
        $this->label = $text;
        yield Workflow::timer(1);
        \array_shift($texts);
        if ($form === 'coalesce') {
            $kept = $text ?? yield $shop->refund();

            return;
        }
        if ($form === 'shifted') {
            if (\array_shift($texts) === null) {
                yield $shop->refund();
            }

            return;
        }
        if ($form === 'nullable') {
            $discount = yield $shop->discount();
            if ($discount === null) {
                yield $shop->refund();
            }

            return;
        }
        if ($form === 'documented') {
            $kind = yield $shop->kind();
            if ($kind->getName() === null) {
                yield $shop->refund();
            }

            return;
        }
        $isNull = match ($form) {
            'identical' => $text === null,
            'different' => !($text !== null),
            'is_null' => \is_null($text),
            'property' => $this->label === null,
        };
        if ($isNull) {
            yield $shop->refund();
        }
    }

    #[SignalMethod]
    public function drop(): void
    {
        $this->label = null;
    }
}
