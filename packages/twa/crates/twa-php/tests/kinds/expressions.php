#!/usr/bin/env php
<?php
declare(strict_types=1);

$text = 'a' . "b" . 1 . 1.5 . true . __LINE__;
$name = 'text';
$$name = ${'text'} ?? null;
$parts = "x $text {$text} ${name}" . `ls $text` . <<<END
    line $text
    END;
$list = [1, 'k' => 2, ...[3], &$text];
$old = array(1, 2);
[, $first] = $list;
list($second) = $list;
$list[] = -$first + ++$second;
$second--;
$first .= 'x';
$value = (int) $first ? $first : @$second;
$value ??= isset($list[0], $value) && !empty($list['k']);
$both = $first |> strlen(...);
$copy = clone new ArrayObject([]);
$class = new class($text) extends ArrayObject implements Countable {
};
$closure = static function (int $a, string ...$rest) use (&$list, $first): ?int {
    return $a;
};
$arrow = fn(int|string $a = 1): int => $a;
$match = match ($first) {
    1, 2 => 'a',
    default => throw new Exception('b'),
};
$object?->field->{$name}->method(...$list, a: 1);
$object?->method();
$object->method(...);
Folder\call(1);
\strlen('a');
Some::make(1);
Some::make(...);
Some::$field = Some::NAME . Some::class . \E_ALL . namespace\NAME;
print 'a';
echo 'a', 'b';
eval('1;');
include 'a.php';
include_once 'a.php';
require 'a.php';
require_once 'a.php';
unset($list[0]);
?>
text <?= $text ?>
<?
$sum = (1 + 2) * 3;
exit(1);
die;
